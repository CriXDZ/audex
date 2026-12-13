use audex_core::{CheckState, DoctorReport, DoctorVerdict};
use console::style;

pub struct DoctorCli;

impl DoctorCli {
    pub fn print_report(report: &DoctorReport) -> bool {
        println!(
            "\n{}  {} • {}",
            style("┌").dim(),
            style("AUDEX DOCTOR").bold(),
            style("Diagnóstico del Sistema").dim()
        );
        println!("{}", style("│").dim());

        for section in &report.sections {
            println!(
                "{}  {}",
                style("◆").green().bold(),
                style(&section.title).bold()
            );
            for entry in &section.checks {
                let sym = match entry.state {
                    CheckState::Ok => style("✓").green().bold().to_string(),
                    CheckState::Warn => style("!").yellow().bold().to_string(),
                    CheckState::Fail => style("✗").red().bold().to_string(),
                };
                let detail = match entry.state {
                    CheckState::Ok => entry.detail.clone(),
                    CheckState::Warn => style(&entry.detail).yellow().to_string(),
                    CheckState::Fail => style(&entry.detail).red().to_string(),
                };
                println!(
                    "{}  {} {:<10} {}",
                    style("│").dim(),
                    sym,
                    style(&entry.label).dim(),
                    detail
                );
            }
            for hint in &section.hints {
                println!(
                    "{}     {} {}",
                    style("│").dim(),
                    style("▸").cyan(),
                    style(hint).dim()
                );
            }
            println!("{}", style("│").dim());
        }

        let (sym, msg) = match report.verdict {
            DoctorVerdict::Ready => (
                style("✓").green().bold().to_string(),
                style(&report.summary).green().bold().to_string(),
            ),
            DoctorVerdict::ReadyWithWarnings(_) => (
                style("!").yellow().bold().to_string(),
                style(&report.summary).yellow().bold().to_string(),
            ),
            DoctorVerdict::MissingDependencies(_) => (
                style("✗").red().bold().to_string(),
                style(&report.summary).red().bold().to_string(),
            ),
        };
        println!("{}  {} {}\n", style("└").dim(), sym, msg);

        report.ready
    }

    pub fn print_report_json(report: &DoctorReport) -> bool {
        let tools: Vec<serde_json::Value> = report
            .sections
            .iter()
            .map(|section| {
                let checks: Vec<serde_json::Value> = section
                    .checks
                    .iter()
                    .map(|c| {
                        serde_json::json!({
                            "label": c.label,
                            "state": c.state.as_str(),
                            "detail": c.detail,
                        })
                    })
                    .collect();
                serde_json::json!({
                    "name": section.key,
                    "title": section.title,
                    "found": section.location.is_some(),
                    "source": section.source,
                    "path": section.location,
                    "version": section.version,
                    "checks": checks,
                    "hints": section.hints,
                })
            })
            .collect();

        let payload = serde_json::json!({
            "ready": report.ready,
            "status": report.status,
            "warnings": report.warnings,
            "failures": report.failures,
            "summary": report.summary,
            "tools": tools,
        });
        println!("{}", payload);
        report.ready
    }
}
