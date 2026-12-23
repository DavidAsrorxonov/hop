//! this file integrates shell snippets

use clap::ValueEnum;

const WRAPPER: &str = include_str!("../../../scripts/hop-wrapper.sh");
const COMPLETION_ZSH: &str = include_str!("../../../scripts/completion.zsh");
const COMPLETION_BASH: &str = include_str!("../../../scripts/completion.bash");

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum Shell {
    Zsh,
    Bash,
}

impl Shell {
    pub fn detect(shell_env: Option<&str>) -> Option<Shell> {
        match shell_env?.rsplit("/").next()? {
            "zsh" => Some(Shell::Zsh),
            "bash" => Some(Shell::Bash),
            _ => None,
        }
    }

    pub fn script(self) -> String {
        let completion = match self {
            Shell::Zsh => COMPLETION_ZSH,
            Shell::Bash => COMPLETION_BASH,
        };
        format!("{WRAPPER}\n{completion}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_shell_from_path() {
        assert_eq!(Shell::detect(Some("/bin/zsh")), Some(Shell::Zsh));
        assert_eq!(
            Shell::detect(Some("/opt/homebrew/bin/bash")),
            Some(Shell::Bash)
        );
        assert_eq!(Shell::detect(Some("/usr/bin/fish")), None);
        assert_eq!(Shell::detect(None), None);
    }

    #[test]
    fn scripts_contain_wrapper_and_matching_completion() {
        let zsh = Shell::Zsh.script();
        let bash = Shell::Bash.script();
        assert!(zsh.contains("hop() {") && zsh.contains("compdef _hop hop"));
        assert!(bash.contains("hop() {") && bash.contains("complete -F _hop_complete hop"));
    }
}
