//! How to treat findings, printed after them when stdout is not a terminal: the reader is then likely a script
//! or an agent, which tends to silence a finding instead of improving the code

use std::io::IsTerminal;

const GUIDANCE: &str = "
A finding marks code that can be better: fix its cause (`spl explain CODE` says how).
Waive only code that is right as it is, and say why the code is right.
Do not add a baseline, exception, rename or level change only to pass.
";

/// Prints the guidance when there are findings and stdout is not a terminal
pub(crate) fn print(findings: bool) {
    if findings && !std::io::stdout().is_terminal() {
        print!("{GUIDANCE}");
    }
}
