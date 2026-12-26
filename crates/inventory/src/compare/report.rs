//! The result of a comparison, as a page with the screens and as a summary for a run on GitHub.

use super::App;
use super::known::{Checked, CheckedApp};

const STYLE: &str = "
:root { color-scheme: light dark; }
body { font: 16px/1.5 system-ui, sans-serif; max-width: 60rem; margin: 2rem auto; padding: 0 1rem; }
section { border-top: 1px solid #8886; padding: 1rem 0; }
.screens { display: flex; gap: 1.5rem; }
figure { margin: 0; flex: 0 1 16rem; }
img { width: 100%; border: 1px solid #8886; border-radius: 1rem; }
li { overflow-wrap: anywhere; }
code { font-size: 0.85em; }
.new { color: light-dark(#b00020, #ff8a80); font-weight: 600; }
";

fn escaped(text: &str) -> String {
    let text = text.replace('&', "&amp;").replace('<', "&lt;");
    text.replace('>', "&gt;").replace('"', "&quot;")
}

pub fn html(apps: &[App], checked: &Checked) -> String {
    let mut page = format!(
        "<!doctype html>\n<html lang=\"en\"><meta charset=\"utf-8\">\n\
         <meta name=\"viewport\" content=\"width=device-width\">\n\
         <title>Paron and Xcode</title>\n<style>{STYLE}</style>\n\
         <h1>The example apps, built with Paron and with Xcode</h1>\n"
    );
    if !checked.gone.is_empty() {
        page += "<h2 class=\"new\">Known differences that are gone</h2>\n<ul>\n";
        for rule in &checked.gone {
            page += &format!("<li><code>{}</code></li>\n", escaped(&rule.line()));
        }
        page += "</ul>\n";
    }
    for (app, CheckedApp { new, known }) in apps.iter().zip(&checked.apps) {
        page += &format!("<section>\n<h2>{}</h2>\n", escaped(&app.name));
        page += "<div class=\"screens\">\n";
        for (tool, screen) in ["Xcode", "Paron"].iter().zip(&app.screens) {
            page += &format!(
                "<figure><figcaption>{tool}</figcaption>\
                 <img alt=\"{} built with {tool}\" src=\"data:image/png;base64,{}\"></figure>\n",
                escaped(&app.name),
                paron::sign::base64(screen)
            );
        }
        page += "</div>\n";
        if !new.is_empty() {
            page += "<p class=\"new\">New differences</p>\n<ul>\n";
            for it in new {
                let (file, text) = (escaped(&it.file), escaped(&it.text));
                page += &format!("<li><code>{file}</code> {text}</li>\n");
            }
            page += "</ul>\n";
        }
        page += "<p>Known differences</p>\n<ul>\n";
        for (rule, all) in known {
            page += &format!("<li>{}\n<details><summary>", escaped(&rule.reason));
            page += &format!("{} in this app</summary>\n<ul>\n", all.len());
            for it in all {
                let (file, text) = (escaped(&it.file), escaped(&it.text));
                page += &format!("<li><code>{file}</code> {text}</li>\n");
            }
            page += "</ul></details></li>\n";
        }
        page += "</ul>\n</section>\n";
    }
    page + "</html>\n"
}

pub fn markdown(apps: &[App], checked: &Checked) -> String {
    let mut text =
        "| App | New differences | Known differences |\n| --- | ---: | ---: |\n".to_string();
    for (app, CheckedApp { new, known }) in apps.iter().zip(&checked.apps) {
        let known: usize = known.iter().map(|(_, all)| all.len()).sum();
        text += &format!("| {} | {} | {known} |\n", app.name, new.len());
    }
    let mut list = |title: &str, lines: Vec<String>| {
        if !lines.is_empty() {
            text += &format!("\n{title}\n\n```\n{}\n```\n", lines.join("\n"));
        }
    };
    for (app, CheckedApp { new, .. }) in apps.iter().zip(&checked.apps) {
        let lines = new.iter().map(|it| format!("{}: {}", it.file, it.text));
        list(&format!("New in {}:", app.name), lines.collect());
    }
    let gone = checked.gone.iter().map(|rule| rule.line()).collect();
    list(
        "Known differences that are gone. Remove them from `known-differences.tsv`:",
        gone,
    );
    text
}
