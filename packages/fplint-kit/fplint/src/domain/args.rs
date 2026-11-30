//! Разбор аргументов командной строки.

pub const HELP: &str = "\
fplint — clippy, собственные правила и карта типов; одна строка на нарушение

Запуск: fplint [параметры] [пути…] [-- аргументы cargo clippy]

  --map          вывести компактную карту типов и сигнатур без тел функций
  --changed      проверять только изменённые и новые .rs файлы по git
  --allow-full-scan  при ошибке git в --changed сообщить и проверить все указанные пути
  --no-clippy    только собственные правила (миллисекунды, без компиляции)
  --pure ИМЯ     каталог или модуль с чистым кодом; можно повторять
                 (по умолчанию: domain, core)
  --chain N      сколько адаптеров допустимо в одной цепочке (по умолчанию: 4)
  --max-lines N  предел нетестовых строк на файл, 0 — без предела (по умолчанию: 350)
  --limit N      максимум нарушений в выводе, 0 — без предела (по умолчанию: 25)
  --base REF     с чем сравнивать тесты и исключения через git diff (по умолчанию: HEAD)
  -h, --help     эта справка

Пути по умолчанию: текущий каталог. Код возврата: 0 — чисто, 1 — есть нарушения
или ошибки компиляции, 2 — анализатор не смог отработать.
Исключение из собственного правила: `// fplint: allow(правило): причина`.";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Config {
    pub paths: Vec<String>,
    pub pure_names: Vec<String>,
    pub chain_limit: usize,
    pub max_lines: usize,
    pub output_limit: usize,
    pub base: String,
    pub run_clippy: bool,
    pub scope: Scope,
    pub cargo_args: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scope {
    Full,
    Changed,
    ChangedOrFull,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Command {
    Run(Config),
    Map(Vec<String>),
    Help,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            paths: Vec::new(),
            pure_names: Vec::new(),
            chain_limit: 4,
            max_lines: 350,
            output_limit: 25,
            base: "HEAD".into(),
            run_clippy: true,
            scope: Scope::Full,
            cargo_args: Vec::new(),
        }
    }
}

pub fn parse(args: &[String]) -> Result<Command, String> {
    let mut config = Config::default();
    let mut changed_only = false;
    let mut allow_full_scan = false;
    let mut map_mode = false;
    let mut rest = args.iter();
    while let Some(arg) = rest.next() {
        let mut value_of = |flag: &str| rest.next().cloned().ok_or(format!("после {flag} нужно значение"));
        match arg.as_str() {
            "-h" | "--help" => return Ok(Command::Help),
            "--map" => map_mode = true,
            "--allow-full-scan" => allow_full_scan = true,
            "--changed" => changed_only = true,
            "--no-clippy" => config.run_clippy = false,
            "--pure" => config.pure_names.push(value_of("--pure")?),
            "--base" => config.base = value_of("--base")?,
            "--chain" => config.chain_limit = parse_usize("--chain", &value_of("--chain")?)?,
            "--max-lines" => config.max_lines = parse_usize("--max-lines", &value_of("--max-lines")?)?,
            "--limit" => config.output_limit = parse_usize("--limit", &value_of("--limit")?)?,
            "--" => config.cargo_args = rest.by_ref().cloned().collect(),
            flag if flag.starts_with('-') => return Err(format!("неизвестный параметр `{flag}`; см. --help")),
            path => config.paths.push(path.to_string()),
        }
    }

    if config.paths.is_empty() {
        config.paths.push(".".to_string());
    }
    if map_mode {
        return Ok(Command::Map(config.paths));
    }
    if config.pure_names.is_empty() {
        config.pure_names = vec!["domain".to_string(), "core".to_string()];
    }
    config.scope = match (changed_only, allow_full_scan) {
        (false, _) => Scope::Full,
        (true, false) => Scope::Changed,
        (true, true) => Scope::ChangedOrFull,
    };
    Ok(Command::Run(config))
}

fn parse_usize(flag: &str, text: &str) -> Result<usize, String> {
    text.parse().map_err(|_| format!("{flag}: `{text}` не число"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(args: &[&str]) -> Config {
        let owned: Vec<String> = args.iter().map(|a| (*a).to_string()).collect();
        match parse(&owned) {
            Ok(Command::Run(config)) => config,
            other => panic!("ожидался запуск, получено {other:?}"),
        }
    }

    #[test]
    fn defaults() {
        let config = run(&[]);
        assert_eq!(config.paths, vec!["."]);
        assert_eq!(config.pure_names, vec!["domain", "core"]);
        assert_eq!(
            (config.chain_limit, config.max_lines, config.output_limit),
            (4, 350, 25)
        );
        assert_eq!(
            (config.base.as_str(), config.run_clippy, config.scope),
            ("HEAD", true, Scope::Full)
        );
    }

    #[test]
    fn flags_paths_and_cargo_args() {
        let config = run(&[
            "--no-clippy",
            "--changed",
            "--pure",
            "rules",
            "--chain",
            "3",
            "--max-lines",
            "200",
            "--limit",
            "10",
            "crates/a",
            "--",
            "-p",
            "a",
        ]);
        assert_eq!(config.paths, vec!["crates/a"]);
        assert_eq!(config.pure_names, vec!["rules"]);
        assert_eq!(
            (config.chain_limit, config.max_lines, config.output_limit),
            (3, 200, 10)
        );
        assert_eq!((config.run_clippy, config.scope), (false, Scope::Changed));
        assert_eq!(config.cargo_args, vec!["-p", "a"]);
    }

    #[test]
    fn map_mode_collects_paths_with_default() {
        let owned = |args: &[&str]| args.iter().map(|a| (*a).to_string()).collect::<Vec<String>>();
        assert_eq!(parse(&owned(&["--map"])), Ok(Command::Map(vec![".".to_string()])));
        assert_eq!(
            parse(&owned(&["--map", "src/domain"])),
            Ok(Command::Map(vec!["src/domain".to_string()]))
        );
    }

    #[test]
    fn bad_input_is_an_error_not_a_default() {
        let owned = |args: &[&str]| args.iter().map(|a| (*a).to_string()).collect::<Vec<String>>();
        assert!(parse(&owned(&["--chain", "many"])).is_err());
        assert!(parse(&owned(&["--max-lines", "-1"])).is_err());
        assert!(parse(&owned(&["--limit", "abc"])).is_err());
        assert!(parse(&owned(&["--base"])).is_err());
        assert!(parse(&owned(&["--wat"])).is_err());
        assert_eq!(parse(&owned(&["src", "--help"])), Ok(Command::Help));
    }
}
