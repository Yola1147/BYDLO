//! BYDLO desktop application. Desktop and CLI entry points.
//! Keep console diagnostics bilingual. Recovery can run before preferences are
//! loaded, and startup errors may prevent Slint from initializing translations.

mod components;
mod desktop;
mod tray;

use bydlo_runtime::{
    migration::{self, MigrationError, Report},
    recovery::{self, Error, Resource},
    safety::SafetyPolicy,
};
use std::process::ExitCode;

fn main() -> std::process::ExitCode {
    let policy = SafetyPolicy::from_process();
    let mut args = std::env::args_os().skip(1);
    let action = args.next();
    if action.as_deref() == Some("--proxy-guardian".as_ref()) {
        return bydlo_runtime::engines::run_guardian(args.collect());
    }
    if action.as_deref() == Some("component".as_ref()) {
        return components::run(args.collect());
    }
    if action.as_deref() == Some("settings".as_ref())
        && args.next().is_some_and(|a| a == "restore-network")
    {
        return recover(policy, true);
    }
    // Check before automatic recovery, user storage and display initialization.
    start_desktop(bydlo_runtime::desktop::is_linux_root(), || {
        if action.as_deref() == Some("migrate-0.4".as_ref()) {
            return migrate(&args.collect::<Vec<_>>(), migration::local);
        }
        if action.is_none() {
            recover(policy, false);
        }
        match desktop::run(policy) {
            Ok(()) => ExitCode::SUCCESS,
            Err(_) => {
                eprintln!("Не удалось открыть интерфейс / Cannot open desktop UI");
                ExitCode::FAILURE
            }
        }
    })
}

fn migrate(
    args: &[std::ffi::OsString],
    run: impl FnOnce(bool) -> Result<Option<Report>, MigrationError>,
) -> ExitCode {
    let confirm = match args {
        [] => false,
        [arg] if arg == "--confirm" => true,
        _ => {
            eprintln!("bydlo migrate-0.4 [--confirm]");
            return ExitCode::FAILURE;
        }
    };
    match run(confirm) {
        Ok(None) => println!(
            "Найдены данные 0.4. Скопировать профили и язык, если он ещё не выбран?\n\
             Found 0.4 data. Copy profiles and language if unset?\n\
             Для подтверждения выполните / To confirm, run: bydlo migrate-0.4 --confirm"
        ),
        Ok(Some(report)) => {
            println!("Перенесено / Migrated: {}", report.migrated);
            println!("Уже есть / Already present: {}", report.already_present);
            println!(
                "Пропущено / Skipped: {}",
                report.skipped.len() + report.damaged_profiles
            );
            if report.retry_possible() {
                eprintln!(
                    "Разблокируйте хранилище и повторите команду / Unlock the keyring and retry"
                );
                return ExitCode::FAILURE;
            }
            println!("Перенос завершён / Migration complete");
        }
        Err(MigrationError::AlreadyDone) => println!("Перенос уже выполнен / Already migrated"),
        Err(error) => {
            eprintln!(
                "{}",
                match error {
                    MigrationError::NoLegacyData => "Данные 0.4 не найдены / No 0.4 data found",
                    MigrationError::NewerVersion | MigrationError::Damaged =>
                        "Проверьте файл profiles.json версии 0.4 / Check the 0.4 profiles.json file",
                    MigrationError::StateRecovered =>
                        "Сначала восстановите данные 0.9 / Restore 0.9 data first",
                    _ =>
                        "Проверьте файлы и хранилище ключей, затем повторите / Check files and keyring, then retry",
                }
            );
            return ExitCode::FAILURE;
        }
    }
    ExitCode::SUCCESS
}

fn start_desktop(is_linux_root: bool, start: impl FnOnce() -> ExitCode) -> ExitCode {
    if is_linux_root {
        eprintln!(
            "Запустите BYDLO от обычного пользователя без sudo. Для операций с правами root используйте bydlo-helper.\n\
             Run BYDLO as a regular user without sudo. Use bydlo-helper for privileged operations."
        );
        return ExitCode::FAILURE;
    }
    start()
}

fn recover(policy: SafetyPolicy, manual: bool) -> ExitCode {
    let report = match recovery::restore_network(policy) {
        Ok(report) => report,
        Err(Error::Active) => {
            if manual {
                eprintln!("Сеанс активен, настройки сохранены / Active session left untouched");
            }
            return ExitCode::SUCCESS;
        }
        Err(Error::Unavailable) if !manual => return ExitCode::SUCCESS,
        Err(error) => {
            eprintln!(
                "{}",
                match error {
                    Error::Invalid =>
                        "Журнал повреждён или несовместим / Invalid or incompatible journal",
                    Error::Unavailable => "Восстановление отключено / Recovery disabled",
                    _ =>
                        "Не удалось восстановить сеть. Повторите попытку / Network recovery failed. Try again",
                }
            );
            return ExitCode::FAILURE;
        }
    };
    if manual && report.restored.is_empty() && report.skipped.is_empty() && report.retry.is_empty()
    {
        println!("Нечего восстанавливать / Nothing to restore");
    }
    for (label, items) in [
        ("Восстановлено / Restored", &report.restored),
        (
            "Пропущено, значение изменилось / Skipped, value changed",
            &report.skipped,
        ),
        ("Повторите восстановление / Retry recovery", &report.retry),
    ] {
        for resource in items {
            let item = match resource {
                Resource::Proxy => "Прокси / Proxy",
                Resource::Dns => "DNS",
                Resource::Route => "Маршрут / Route",
                Resource::Tun => "TUN",
            };
            println!("{label} — {item}");
        }
    }
    if report.retry.is_empty() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

#[cfg(test)]
mod startup_tests {
    use super::*;

    #[test]
    fn migration_requires_explicit_confirmation() {
        assert_eq!(
            migrate(&[], |confirm| {
                assert!(!confirm);
                Ok(None)
            }),
            ExitCode::SUCCESS
        );
        assert_eq!(
            migrate(&["--confirm".into()], |confirm| {
                assert!(confirm);
                Ok(Some(Default::default()))
            }),
            ExitCode::SUCCESS
        );
        assert_eq!(
            migrate(&["--confirm".into(), "extra".into()], |_| panic!(
                "unexpected migration"
            )),
            ExitCode::FAILURE
        );
    }

    #[test]
    fn linux_root_cannot_reach_recovery_or_the_display() {
        assert_eq!(
            start_desktop(true, || panic!("desktop startup must not run")),
            ExitCode::FAILURE
        );
    }

    #[test]
    fn regular_user_gets_the_desktop_exit_status() {
        assert_eq!(
            start_desktop(false, || ExitCode::from(7)),
            ExitCode::from(7)
        );
    }
}
