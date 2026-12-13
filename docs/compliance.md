# Marco Legal, Política Anti-DRM y Uso Aceptable

[<- Volver al README](../README.md) · [Guía de uso](guide.md) · [Formatos y volumen](profiles.md) · [Doctor y problemas](doctor.md)

Este documento establece el alcance técnico de **Audex**, su política estricta frente a medidas tecnológicas de protección (DRM), su modelo de ejecución local sin telemetría, las obligaciones de uso responsable y el régimen de licencia y limitación de responsabilidad aplicable.

## 1. Naturaleza técnica neutral y usos sustanciales no infractores

**Audex** es una suite de software libre de propósito general orientada al procesamiento local de audio, transcodificación entre formatos estándar (`Opus`, `MP3`, `M4A`, `FLAC`, `WAV`), normalización acústica conforme a **EBU R128 / ITU-R BS.1770 (LUFS)**, medición de pico real y rango dinámico, y organización de metadatos.

Por su arquitectura, Audex posee usos sustanciales no infractores y opera exclusivamente sobre los archivos locales o enlaces públicos que el usuario decide procesar bajo su propia instrucción:

1. **Procesamiento y conversión de archivos locales:** transcodificación bit-exact o controlada, normalización de sonoridad y análisis acústico sobre grabaciones propias, maestros WAV/FLAC y bibliotecas personales.
2. **Obras de dominio público y licencias abiertas:** preservación y ajuste técnico de material publicado bajo licencias Creative Commons, licencias libres o dominio público.
3. **Investigación, docencia y archivo personal autorizado:** estudios de psicoacústica, análisis de compresión perceptual y copias de respaldo legítimas cuando exista autorización del titular o excepción legal aplicable.

Este enfoque de herramienta técnica neutral es consistente con los estándares internacionales sobre medidas tecnológicas de protección —incluyendo la **Sección 1201 de la Digital Millennium Copyright Act (17 U.S.C. § 1201)**— y con el ordenamiento jurídico colombiano en materia de propiedad intelectual: **Ley 23 de 1982**, **Decisión Andina 351 de 1993**, **Ley 1915 de 2018** y **Artículo 272 del Código Penal Colombiano (Ley 599 de 2000)**.

## 2. Política estricta Anti-DRM

Audex mantiene una prohibición técnica y editorial absoluta frente a la elusión de protecciones digitales:

- **Sin mecanismos de elusión:** el código fuente y los binarios distribuidos no incluyen, integran, facilitan ni promocionan claves, descifradores ni procedimientos destinados a eludir, desactivar o vulnerar medidas tecnológicas efectivas de control de acceso o copia, tales como **Widevine**, **FairPlay**, **PlayReady**, cifrado propietario o muros de pago.
- **Fuentes no soportadas:** si una fuente multimedia exige una licencia DRM, un descifrado protegido o controles de acceso restringido sin autorización del titular, el procesamiento no está soportado ni permitido.

## 3. Ejecución 100% local y cero alojamiento

Audex funciona íntegramente en el equipo del usuario:

- **Cero servidores propios:** el proyecto no opera servidores intermedios, proxies de descarga, sistemas de caché remota, indexadores de medios ni infraestructura de retransmisión.
- **Cero almacenamiento de terceros:** Audex no aloja, distribuye ni pone a disposición del público archivos de audio, video o metadatos pertenecientes a terceros.

## 4. Privacidad, protección de datos y cero telemetría

En consonancia con el principio de minimización de datos y el régimen colombiano de protección de datos personales (**Ley Estatutaria 1581 de 2012** — *Habeas Data*):

- **Sin telemetría ni analítica:** Audex no recopila, almacena, transmite ni comercializa datos personales, direcciones IP, historial de enlaces procesados, bibliotecas locales ni métricas de uso.
- **Única conexión automática en escritorio:** en **Audex Studio**, el actualizador realiza únicamente una consulta HTTPS anónima de solo lectura al manifiesto público `latest.json` alojado en **GitHub Releases** para comprobar si existe una nueva versión firmada del software. No se envían identificadores de dispositivo ni datos de actividad del usuario.

## 5. Credenciales y sesiones de usuario (`--cookies`)

La herramienta de terminal (`Audex CLI`) ofrece el parámetro opcional `--cookies` para escenarios técnicos específicos. Su uso está sujeto a estas reglas estrictas:

- Debe emplearse **exclusivamente** para acceder a recursos propios o repositorios en los que el usuario titular cuente con autorización expresa y legítima.
- Cualquier uso de archivos de sesión corre bajo la exclusiva responsabilidad del usuario frente a las leyes vigentes y a los términos de servicio de la fuente correspondiente.
- Está prohibido utilizar este parámetro para evadir controles de acceso no autorizados o vulnerar restricciones técnicas de terceros.

## 6. Independencia de marcas

Audex es un proyecto independiente desarrollado por su comunidad y **no está afiliado, respaldado, patrocinado ni asociado** con plataformas de streaming, servicios de distribución digital, redes sociales ni proveedores de contenido de terceros.

Cualquier mención técnica a estándares abiertos o formatos de archivo se realiza únicamente con fines descriptivos e interoperables; las marcas registradas mencionadas en cualquier contexto técnico pertenecen exclusivamente a sus respectivos titulares.

## 7. Canal oficial de notificaciones (Propiedad Intelectual / DMCA)

Debido a que Audex **no aloja, indexa ni retransmite contenido multimedia de terceros**, no existen archivos de medios alojados en este repositorio ni en su infraestructura.

Para cualquier notificación formal relacionada exclusivamente con el **código fuente o la documentación** alojados en el repositorio oficial (`https://github.com/CriXDZ/audex`), utiliza únicamente los canales públicos y oficiales del proyecto en GitHub:

- **Reportes generales y avisos sobre documentación o código:** [GitHub Issues](https://github.com/CriXDZ/audex/issues)
- **Reportes privados de seguridad o vulnerabilidades:** [GitHub Security Advisories](https://github.com/CriXDZ/audex/security/advisories)

## 8. Licencia Apache 2.0, exención de garantías y limitación de responsabilidad

Audex se distribuye bajo los términos íntegros de la **Apache License, Version 2.0**, cuyo texto completo figura en [LICENSE](../LICENSE).

Conforme a las **Secciones 7 y 8** de dicha licencia, el software se proporciona **"TAL CUAL" ("AS IS")**, sin garantías ni condiciones de ningún tipo, expresas o implícitas (incluyendo título, no infracción, comerciabilidad o idoneidad para un propósito particular). En ningún caso los autores o colaboradores serán responsables por daños directos, indirectos, incidentales, especiales o consecuentes derivados del uso o la imposibilidad de uso del software.
