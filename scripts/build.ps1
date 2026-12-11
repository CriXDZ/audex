[CmdletBinding()]
param(
    [ValidateSet("all", "cli", "desktop")]
    [string]$Target = "all",

    [ValidateSet("release", "debug")]
    [string]$Mode = "release",

    [switch]$Bundle,
    [switch]$SkipChecks,
    [switch]$Clean
)

Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

function Invoke-Step {
    param(
        [Parameter(Mandatory = $true)][string]$Label,
        [Parameter(Mandatory = $true)][scriptblock]$Action
    )
    Write-Host "[BUILD] $Label" -ForegroundColor Cyan
    & $Action
    if ($LASTEXITCODE -ne 0) {
        throw "Fallo en '$Label' (codigo de salida: $LASTEXITCODE)."
    }
}

function Write-Sha256File {
    param(
        [Parameter(Mandatory = $true)][string]$FilePath
    )
    $hash = (Get-FileHash -Path $FilePath -Algorithm SHA256).Hash.ToLowerInvariant()
    $fileName = Split-Path -Path $FilePath -Leaf
    $hashFile = "$FilePath.sha256"
    Set-Content -Path $hashFile -Value "$hash  $fileName" -Encoding Ascii
    return $hashFile
}

function Ensure-FrontendBuild {
    param(
        [Parameter(Mandatory = $true)][string]$UiDir
    )
    Push-Location $UiDir
    try {
        if (-not (Test-Path (Join-Path $UiDir "node_modules"))) {
            Invoke-Step "Instalando dependencias frontend (npm.cmd ci)" {
                & npm.cmd ci
            }
        }
        Invoke-Step "Validando tipos TypeScript (npx.cmd tsc --noEmit)" {
            & npx.cmd tsc --noEmit
        }
        Invoke-Step "Ejecutando ESLint frontend (npm.cmd run lint)" {
            & npm.cmd run lint
        }
        Invoke-Step "Verificando codigo muerto con Knip (npm.cmd run knip)" {
            & npm.cmd run knip
        }
        Invoke-Step "Ejecutando pruebas frontend Vitest (npm.cmd test)" {
            & npm.cmd test
        }
        Invoke-Step "Compilando bundle frontend (npm.cmd run build)" {
            & npm.cmd run build
        }
    }
    finally {
        Pop-Location
    }
}

$totalWatch = [System.Diagnostics.Stopwatch]::StartNew()
$repoRoot = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
$cargoTomlPath = Join-Path $repoRoot "Cargo.toml"
$distRoot = Join-Path $repoRoot "dist"
$uiDir = Join-Path $repoRoot "crates\audex-desktop\ui"
$desktopDir = Join-Path $repoRoot "crates\audex-desktop"
$tauriConfPath = Join-Path $desktopDir "tauri.conf.json"

$cargoContent = Get-Content -Path $cargoTomlPath -Raw
$versionMatch = [regex]::Match($cargoContent, '(?m)^\s*version\s*=\s*"([^"]+)"')
$version = if ($versionMatch.Success) { $versionMatch.Groups[1].Value } else { "unknown" }

Write-Host "============================================================" -ForegroundColor DarkGray
Write-Host " AUDEX BUILD PIPELINE | v$version | Target=$Target | Mode=$Mode | Bundle=$($Bundle.IsPresent)" -ForegroundColor White
Write-Host " Raiz: $repoRoot" -ForegroundColor DarkGray
Write-Host "============================================================" -ForegroundColor DarkGray

$artifacts = New-Object System.Collections.Generic.List[object]
$frontendBuilt = $false

Push-Location $repoRoot
try {
    if ($Clean -and (Test-Path $distRoot)) {
        Write-Host "[BUILD] Limpiando carpeta dist/..." -ForegroundColor Yellow
        Remove-Item -Path $distRoot -Recurse -Force
    }

    if (-not $SkipChecks) {
        if (-not (Test-Path (Join-Path $uiDir "dist"))) {
            Ensure-FrontendBuild -UiDir $uiDir
            $frontendBuilt = $true
        }

        Invoke-Step "Verificando formato Rust (cargo fmt --all -- --check)" {
            & cargo fmt --all -- --check
        }
        Invoke-Step "Ejecutando Clippy estricto (cargo clippy --workspace --all-targets -- -D warnings)" {
            & cargo clippy --workspace --all-targets -- -D warnings
        }
        Invoke-Step "Ejecutando suite de pruebas del workspace (cargo test --workspace)" {
            & cargo test --workspace
        }
    }

    if ($Target -eq "all" -or $Target -eq "cli") {
        $cliWatch = [System.Diagnostics.Stopwatch]::StartNew()
        $cargoArgs = @("build", "-p", "audex")
        if ($Mode -eq "release") {
            $cargoArgs += "--release"
        }

        Invoke-Step "Compilando binario CLI (cargo $($cargoArgs -join ' '))" {
            & cargo @cargoArgs
        }

        $cliSource = Join-Path $repoRoot "target\$Mode\audex.exe"
        if (-not (Test-Path $cliSource)) {
            throw "No se encontro el binario CLI esperado en: $cliSource"
        }

        $cliOutDir = Join-Path $distRoot "cli"
        New-Item -ItemType Directory -Path $cliOutDir -Force | Out-Null
        $cliDest = Join-Path $cliOutDir "audex.exe"
        Copy-Item -Path $cliSource -Destination $cliDest -Force
        $cliHash = Write-Sha256File -FilePath $cliDest
        $cliWatch.Stop()

        $artifacts.Add([pscustomobject]@{
            Component = "CLI"
            Path      = $cliDest
            Sha256    = $cliHash
            SizeMiB   = [math]::Round(((Get-Item $cliDest).Length / 1MB), 2)
            Elapsed   = [math]::Round($cliWatch.Elapsed.TotalSeconds, 2)
        })
    }

    if ($Target -eq "all" -or $Target -eq "desktop") {
        $deskWatch = [System.Diagnostics.Stopwatch]::StartNew()

        if (-not $frontendBuilt) {
            Ensure-FrontendBuild -UiDir $uiDir
            $frontendBuilt = $true
        }

        $tauriArgs = @("--yes", "@tauri-apps/cli@2", "build")
        if ($Mode -eq "debug") {
            $tauriArgs += "--debug"
        }
        if (-not $Bundle) {
            $tauriArgs += "--no-bundle"
        }

        Push-Location $desktopDir
        try {
            Invoke-Step "Compilando Desktop Tauri v2 (npx.cmd $($tauriArgs -join ' '))" {
                & npx.cmd @tauriArgs
            }
        }
        finally {
            Pop-Location
        }

        $tauriConf = Get-Content -Path $tauriConfPath -Raw | ConvertFrom-Json
        $productBin = if ($tauriConf.productName) { "$($tauriConf.productName).exe" } else { "" }
        $candidatePaths = @(
            (Join-Path $repoRoot "target\$Mode\audex-desktop.exe")
        )
        if (-not [string]::IsNullOrWhiteSpace($productBin)) {
            $candidatePaths += (Join-Path $repoRoot "target\$Mode\$productBin")
        }

        $deskSource = $candidatePaths | Where-Object { Test-Path $_ } | Select-Object -First 1
        if (-not $deskSource) {
            throw "No se encontro el ejecutable Desktop en: $($candidatePaths -join ', ')"
        }

        $deskOutDir = Join-Path $distRoot "desktop"
        New-Item -ItemType Directory -Path $deskOutDir -Force | Out-Null
        $deskDest = Join-Path $deskOutDir "Audex-Studio.exe"
        Copy-Item -Path $deskSource -Destination $deskDest -Force
        $deskHash = Write-Sha256File -FilePath $deskDest
        $deskWatch.Stop()

        $artifacts.Add([pscustomobject]@{
            Component = "Desktop"
            Path      = $deskDest
            Sha256    = $deskHash
            SizeMiB   = [math]::Round(((Get-Item $deskDest).Length / 1MB), 2)
            Elapsed   = [math]::Round($deskWatch.Elapsed.TotalSeconds, 2)
        })

        if ($Bundle) {
            $installersOutDir = Join-Path $deskOutDir "installers"
            New-Item -ItemType Directory -Path $installersOutDir -Force | Out-Null

            $bundlePatterns = @(
                (Join-Path $repoRoot "target\$Mode\bundle\nsis\*.exe"),
                (Join-Path $repoRoot "target\$Mode\bundle\msi\*.msi")
            )
            $foundInstallers = @()
            foreach ($pattern in $bundlePatterns) {
                $foundInstallers += Get-ChildItem -Path $pattern -File -ErrorAction SilentlyContinue
            }

            if ($foundInstallers.Count -eq 0) {
                throw "Se solicito -Bundle pero no se encontraron instaladores en target\$Mode\bundle\nsis o msi."
            }

            foreach ($inst in $foundInstallers) {
                $instDest = Join-Path $installersOutDir $inst.Name
                Copy-Item -Path $inst.FullName -Destination $instDest -Force
                $instHash = Write-Sha256File -FilePath $instDest
                $artifacts.Add([pscustomobject]@{
                    Component = "Installer"
                    Path      = $instDest
                    Sha256    = $instHash
                    SizeMiB   = [math]::Round(((Get-Item $instDest).Length / 1MB), 2)
                    Elapsed   = 0.0
                })
            }
        }
    }
}
finally {
    Pop-Location
}

$totalWatch.Stop()

Write-Host ""
Write-Host "============================================================" -ForegroundColor Green
Write-Host " COMPILACION COMPLETADA | Audex v$version | Tiempo total: $([math]::Round($totalWatch.Elapsed.TotalSeconds, 2)) s" -ForegroundColor Green
Write-Host "============================================================" -ForegroundColor Green
foreach ($item in $artifacts) {
    $relPath = $item.Path.Replace("$repoRoot\", "")
    $relHash = $item.Sha256.Replace("$repoRoot\", "")
    Write-Host (" - [{0,-9}] {1} ({2:N2} MiB, {3} s)" -f $item.Component, $relPath, $item.SizeMiB, $item.Elapsed) -ForegroundColor White
    Write-Host ("              SHA256: {0}" -f $relHash) -ForegroundColor DarkGray
}
Write-Host "============================================================" -ForegroundColor Green
