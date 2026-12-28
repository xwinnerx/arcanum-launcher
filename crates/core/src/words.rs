//! All the words of the launcher, in both languages: a word that lacks one of them does not compile.

use crate::build::{Build, Version};
use crate::model::Why;
use crate::port::Lang;
use crate::system::System;

macro_rules! words {
    ($($name:ident: $ru:literal, $en:literal;)*
     @by_system { $($own:ident: $wru:literal, $wen:literal; $lru:literal, $len:literal; $mru:literal, $men:literal;)* }) => {
        #[derive(Debug)]
        pub struct Words {
            lang: Lang,
            system: System,
            $(pub $name: &'static str,)*
            $(pub $own: &'static str,)*
        }

        /// By the language and the system, in the order of `System::ALL`.
        static RU: [Words; 3] = [
            Words { lang: Lang::Ru, system: System::Windows, $($name: $ru,)* $($own: $wru,)* },
            Words { lang: Lang::Ru, system: System::Linux, $($name: $ru,)* $($own: $lru,)* },
            Words { lang: Lang::Ru, system: System::Mac, $($name: $ru,)* $($own: $mru,)* },
        ];
        static EN: [Words; 3] = [
            Words { lang: Lang::En, system: System::Windows, $($name: $en,)* $($own: $wen,)* },
            Words { lang: Lang::En, system: System::Linux, $($name: $en,)* $($own: $len,)* },
            Words { lang: Lang::En, system: System::Mac, $($name: $en,)* $($own: $men,)* },
        ];

        #[cfg(test)]
        const ALL: &[(&str, &str, &str)] = &[
            $((stringify!($name), $ru, $en),)*
            $((stringify!($own), $wru, $wen), (stringify!($own), $lru, $len), (stringify!($own), $mru, $men),)*
        ];
    };
}

words! {
    // the bar on top
    game: "Игра", "Game";
    news: "Новости", "News";
    feedback: "Отзыв", "Feedback";
    settings: "Настройки", "Settings";
    update_own: "Обновить лаунчер", "Update launcher";
    own_after_game: "Сначала закройте игру: для обновления лаунчер перезапустится", "Close the game first: the launcher restarts to update";
    own_after_install: "Сначала дождитесь установки игры: для обновления лаунчер перезапустится", "Let the game finish installing first: the launcher restarts to update";
    own_after_report: "Сначала закончите отзыв или сотрите его текст: лаунчер перезапустится", "Finish the feedback or erase its text first: the launcher will restart";
    own_damaged: "Лаунчер не обновился: файл новой версии повреждён", "The launcher was not updated: the file of the new version is damaged";
    own_no_connection: "Лаунчер не обновился: связь прервалась. Нажмите ещё раз, скачанное сохранилось", "The launcher was not updated: the connection was lost. Press again, what came is kept";
    own_withdrawn: "Лаунчер не обновился: этой версии на сервере больше нет", "The launcher was not updated: this version is no longer on the server";
    own_not_loaded: "Лаунчер не обновился", "The launcher was not updated";
    minimise: "Свернуть", "Minimise";
    maximise: "Развернуть", "Maximise";
    restore: "Вернуть размер", "Restore";
    close: "Закрыть", "Close";

    // the window that installs the launcher, and takes it away
    setup_about: "Лаунчер ремейка Arcanum: поставит игру, когда она выйдет, и будет её обновлять. Права администратора не нужны.", "The launcher of the remake of Arcanum: it installs the game once it is out and keeps it up to date. No administrator rights needed.";
    setup_over: "Сохранения, настройки и установленная игра останутся.", "Saves, settings and the installed game stay.";
    setup_same: "Эта версия уже установлена.", "This version is installed already.";
    setup_newer: "Установлена более новая версия, менять её не нужно.", "A newer version is installed; there is no need to change it.";
    setup_desktop: "Ярлык на рабочем столе", "Shortcut on the desktop";
    setup_again: "Установить заново", "Install again";
    setup_open: "Открыть", "Open";
    setup_working: "Устанавливаем…", "Installing…";
    setup_done_bare: "Лаунчер установлен.", "The launcher is installed.";
    setup_no_shortcut: "Ярлык не создан", "A shortcut was not made";
    own_update_about: "Лаунчер обновляется и сейчас откроется снова. Сохранения, настройки и установленная игра останутся.", "The launcher is being updated and will open again in a moment. Saves, settings and the installed game stay.";
    own_not_updated_about: "Прежняя версия осталась на месте, ей можно пользоваться дальше.", "The version before is still in its place and works as it did.";
    own_updating: "Обновляем…", "Updating…";
    try_again: "Повторить", "Try again";
    remove: "Удалить", "Remove";
    remove_title: "Удалить лаунчер?", "Remove the launcher?";
    remove_about: "Лаунчер и установленная через него игра будут удалены. Сохранения, настройки и отзывы останутся.", "The launcher and the game installed with it will be removed. Saves, settings and feedback stay.";
    removing: "Удаляем…", "Removing…";
    // where the system has no list of programs to do it from
    remove_own: "Удалить лаунчер", "Remove the launcher";
    remove_own_about: "Вместе с игрой. Сохранения останутся, если не решите иначе", "With the game. The saves stay unless you say otherwise";
    remove_after_game: "Сначала закройте игру", "Close the game first";
    remove_after_install: "Сначала дождитесь установки игры или отмените её", "Let the game finish installing first, or cancel it";
    remove_after_report: "Сначала закончите отзыв или сотрите его текст", "Finish the feedback or erase its text first";
    setup_comment: "Ремейк Arcanum", "A remake of Arcanum";
    remove_box: "Удалить и сохранения, настройки, отзывы", "Remove saves, settings and feedback too";
    remove_all_about: "Лаунчер, игра, сохранения, настройки и отзывы будут удалены. Вернуть их будет нельзя.", "The launcher, the game, saves, settings and feedback will be removed. There is no way to get them back.";
    removed: "Лаунчер удалён", "The launcher is removed";
    removed_about: "Сохранения остались в своей папке.", "Your saves are still in their folder.";
    removed_other_about: "Что осталось, лежит в папке лаунчера.", "What is left is in the folder of the launcher.";
    removed_all_about: "После него ничего не осталось.", "Nothing is left behind.";
    not_brought: "Новая версия игры не скопировалась", "The new version of the game was not copied";
    not_removed: "Не удалилось", "Not removed";
    files_are_held: "Файлы заняты: игра ещё открыта или их держит другая программа. Закройте её и нажмите ещё раз.", "The files are in use: the game is still open, or another program holds them. Close it and press again.";
    close_first: "Лаунчер или окно его установки открыты. Закройте и попробуйте ещё раз.", "The launcher or the window that installs it is open. Close it and try again.";

    // the page of the game
    fresh: "Что нового", "What's new";
    whats_new: "что нового", "what's new";
    all_news: "все новости", "all news";
    more: "Ещё", "More";

    // the card
    choose_folder: "Указать папку", "Choose folder";
    install: "Установить", "Install";
    cancel: "Отмена", "Cancel";
    play: "Играть", "Play";
    running: "Запущена", "Running";
    looking: "Ищем оригинал на компьютере…", "Looking for the original…";
    wait: "Поиск…", "Searching…";
    no_original: "Оригинал не найден", "Original not found";
    not_installed: "Сам ремейк ещё не вышел", "The remake itself is not out yet";
    no_list: "Не удалось прочитать список версий", "The list of versions could not be read";
    asking: "Проверяем, какие версии вышли…", "Checking which versions are out…";
    ask: "Проверить обновления", "Check for updates";
    ask_again: "Проверить снова", "Check again";
    list_not_kept: "Список версий не записался", "The list of versions was not saved";
    nothing_new: "Новых версий игры пока нет", "There is no newer version of the game yet";
    no_connection: "Нет связи с сервером обновлений", "No connection to the update server";
    connection_lost: "Связь прервалась, скачанное сохранилось", "The connection was lost, what came is kept";
    withdrawn: "Этой версии на сервере больше нет", "This version is no longer on the server";
    missing: "Файлов версии нет. Откройте установщик ещё раз", "The files of this version are gone. Open the setup file again";
    unchecked: "обновления не проверены", "updates not checked";
    crashed: "Игра закрылась с ошибкой", "The game closed with an error";
    what_to_do: "что сделать", "what to do";
    damaged: "Архив новой версии повреждён, она не установлена", "The new version is damaged and was not installed";
    not_loaded: "Не установилось", "Not installed";
    tell: "сообщить", "report it";

    // the menu of the card
    original: "Оригинал", "Original";
    original_folder: "Папка оригинала", "Original game folder";
    saves_folder: "Папка сохранений", "Saves folder";
    another_folder: "Указать другую папку оригинала…", "Choose another original game folder…";
    logs: "Журналы игры и лаунчера", "Logs of the game and the launcher";
    game_log: "Журнал игры", "Game log";

    // feedback
    feedback_note: "Отправлять отсюда пока некуда: отзыв сохранится в папку, её можно переслать автору.", "Feedback cannot be sent from here yet: it is saved to a folder you can pass on to the author.";
    feedback_goes: "Уйдёт: текст, контакт, версии игры, лаунчера и системы, последний сбой и отмеченное.", "Sent: text, contact, versions of the game, launcher and system, the last crash, what is ticked.";
    bug: "Ошибка", "Bug";
    idea: "Идея", "Idea";
    translation: "Перевод", "Translation";
    what_happened: "Что случилось", "What happened";
    what_idea: "Что предложить", "What you suggest";
    what_translation: "Где и что не так", "What is wrong, and where";
    contact: "Как с вами связаться (по желанию)", "How to reach you (optional)";
    contact_hint: "почта, Telegram или Discord — если нужен ответ", "e-mail, Telegram or Discord, if you want an answer";
    attach: "Приложить", "Attach";
    nothing_to_attach: "Журнала и сохранений пока нет: игра ещё не запускалась.", "No log and no saves yet: the game has not been started.";
    too_large: "не уйдёт, слишком большое", "too large to be sent";
    view: "Посмотреть", "View";
    anonymous: "Ваше имя пользователя убирается из путей в журнале.", "Your user name is taken out of the paths in the logs.";
    keep: "Сохранить", "Save";
    send: "Отправить", "Send";
    saved: "Отзыв сохранён", "Feedback saved";
    sending: "Отзыв отправляется…", "Sending the feedback…";
    not_sent_no_connection: "Нет связи. Отзыв сохранён и уйдёт при следующем запуске лаунчера", "No connection. The feedback is saved and goes when the launcher is next opened";
    not_sent_full: "Сегодня отзывов слишком много. Этот сохранён и уйдёт в другой день", "Too much feedback came today. Yours is saved and goes another day";
    not_sent_refused: "Отзыв не дошёл. Он сохранён, лаунчер попробует при следующем запуске", "The feedback did not get through. It is saved, and is tried again when the launcher is next opened";
    not_sent: "Отзыв сохранён и уйдёт при следующем запуске", "The feedback is saved and goes at the next start";
    open_folder: "Открыть папку", "Open folder";

    // the letter that is saved
    letter_contact: "Как связаться", "Contact";
    letter_game: "Игра", "Game";
    letter_launcher: "Лаунчер", "Launcher";
    letter_system: "Система", "System";

    // settings
    launcher_folder: "Папка лаунчера", "Launcher folder";
    launcher_version: "Версия лаунчера", "Launcher version";
    not_chosen: "не найдена", "not found";
    change: "Изменить", "Change";
    open: "Открыть", "Open";
    done: "Готово", "Done";

    // thanks
    thanks: "Благодарности", "Credits";
    back: "← К игре", "← Back to the game";
    origin: "ОРИГИНАЛЬНАЯ ИГРА", "THE ORIGINAL GAME";
    helpers: "РАБОТЫ ДРУГИХ АВТОРОВ", "WORK OF OTHERS";
    programs: "ПРОГРАММЫ", "SOFTWARE";
    window_of: "окно лаунчера", "the launcher window";

    // what to allow when the system or the antivirus is in the way
    protection_files: "Файл пропал, или к нему нет доступа", "A file is gone or cannot be opened";
    protection_folders: "Не создаётся ярлык или не записывается файл", "A shortcut is not made, or a file is not written";
    protection_net: "Нет связи, хотя интернет работает", "No connection, though the internet works";

    // what did not work
    no_window: "Лаунчер не смог показать окно. Обычно виноват старый драйвер видеокарты: обновите его и попробуйте ещё раз.", "The launcher could not show its window. As a rule an old driver of the video card is to blame: update it and try again.";
    broke: "Лаунчер закрылся из-за ошибки. Что случилось, записано в его журнале launcher.log.", "The launcher has closed because of an error. What happened is in its log, launcher.log.";
    open_already: "Лаунчер или окно его установки уже открыты.", "The launcher or the window that installs it is open already.";
    not_saved: "Отзыв не сохранился", "The feedback was not saved";
    not_shown: "Не открылось", "Could not open";
    no_log: "Журнала пока нет: игра ещё не запускалась", "No log yet: the game has not been started";
    no_copies: "Копий сохранений пока нет", "There are no copies of the saves yet";
    not_kept: "Настройки не сохранились", "The settings were not saved";

    @by_system {
        // of Windows, of Linux, of macOS
        setup_done: "Готово. Лаунчер есть в меню «Пуск».", "Done. The launcher is in the Start menu.";
            "Готово. Лаунчер есть в меню программ.", "Done. The launcher is in the menu of programs.";
            "Готово. Лаунчер лежит в папке Applications в вашей личной папке, Spotlight его найдёт.", "Done. The launcher is in the folder Applications in your home folder; Spotlight finds it.";
        setup_allow_shortcut: "Ярлык не создан: Windows не даёт. Разрешите лаунчер в контролируемом доступе к папкам.", "A shortcut was not made: Windows denies it. Allow the launcher in Controlled folder access.";
            "Ярлык не создан: в эту папку нельзя писать.", "A shortcut was not made: that folder cannot be written to.";
            "Ярлык не создан: macOS не даёт. Разрешите лаунчеру доступ к рабочему столу.", "A shortcut was not made: macOS denies it. Allow the launcher to access the desktop.";
        protection: "Если мешает Windows или антивирус", "If Windows or the antivirus is in the way";
            "Если что-то мешает", "If something is in the way";
            "Если мешает macOS", "If macOS is in the way";
        protection_files_how: "Безопасность Windows → Защита от вирусов и угроз → Журнал защиты. Если там лаунчер или игра, разрешите их.", "Windows Security → Virus & threat protection → Protection history. If the launcher or the game is there, allow it.";
            "Проверьте, что папка лаунчера принадлежит вам и в неё можно писать.", "Check that the folder of the launcher is yours and can be written to.";
            "Системные настройки → Конфиденциальность и безопасность. Если внизу сказано о лаунчере или игре, нажмите «Всё равно открыть».", "System Settings → Privacy & Security. If the launcher or the game is named at the bottom, press Open Anyway.";
        protection_folders_how: "Там же → Управление защитой от программ-шантажистов → Разрешить работу приложения через контролируемый доступ к папкам.", "In the same place → Manage ransomware protection → Allow an app through Controlled folder access.";
            "Проверьте, что на диске есть место и он не открыт только для чтения.", "Check that there is room on the disk and that it is not read-only.";
            "Там же → Файлы и папки → разрешите лаунчеру нужную папку.", "In the same place → Files & Folders → allow the launcher that folder.";
        protection_net_how: "Проверьте VPN и прокси, потом Брандмауэр и защита сети → Разрешить работу с приложением через брандмауэр.", "Check the VPN and the proxy, then Firewall & network protection → Allow an app through firewall.";
            "Проверьте VPN и брандмауэр. Прокси лаунчер берёт только из переменной HTTPS_PROXY.", "Check the VPN and the firewall. A proxy is taken only from the variable HTTPS_PROXY.";
            "Проверьте VPN и прокси, потом Системные настройки → Сеть → Брандмауэр.", "Check the VPN and the proxy, then System Settings → Network → Firewall.";
        protection_never: "Саму защиту отключать не нужно. Smart App Control исключений не делает: с ним неподписанная программа может не запуститься.", "Do not turn the protection itself off. Smart App Control makes no exceptions: with it a program without a signature may not start.";
            "Саму защиту системы отключать не нужно.", "Do not turn the protection of the system itself off.";
            "Саму защиту macOS отключать не нужно.", "Do not turn the protection of macOS itself off.";
        open_security: "Безопасность Windows", "Windows Security";
            "Защита системы", "Protection of the system";
            "Системные настройки", "System Settings";
        denied: "Windows не даёт доступа", "Windows denies access";
            "нет доступа", "access is denied";
            "macOS не даёт доступа", "macOS denies access";
        blocked: "остановила защита", "stopped by security software";
            "остановила система", "stopped by the system";
            "остановила macOS", "stopped by macOS";
    }
}

/// A line to measure a font by; no one sees it.
pub const SAMPLE: &str = "The game did not start: the system denies access. Игра не запустилась: система не даёт доступа.";

impl Words {
    /// For what names no system, such as a letter.
    pub fn of(lang: Lang) -> &'static Words {
        Words::on(System::Windows, lang)
    }

    pub fn on(system: System, lang: Lang) -> &'static Words {
        let of = match lang {
            Lang::Ru => &RU,
            Lang::En => &EN,
        };
        &of[system as usize]
    }

    /// One of two: the text of the language there is.
    fn say(&self, ru: String, en: String) -> String {
        match self.lang {
            Lang::Ru => ru,
            Lang::En => en,
        }
    }

    pub fn update_to(&self, version: Version) -> String {
        self.say(
            format!("Обновить до {version}"),
            format!("Update to {version}"),
        )
    }

    pub fn own_loading(&self, percent: u8) -> String {
        format!("{} {percent}%", self.own_updating)
    }

    pub fn own_updated(&self, version: Version) -> String {
        self.say(
            format!("Лаунчер обновлён до версии {version}"),
            format!("The launcher is updated to version {version}"),
        )
    }

    pub fn sent(&self, number: u32) -> String {
        self.say(
            format!("Отзыв отправлен, его номер {number}. Спасибо!"),
            format!("Feedback sent, its number is {number}. Thank you!"),
        )
    }

    pub fn is_out(&self, version: Version) -> String {
        self.say(
            format!("Вышла версия {version}"),
            format!("Version {version} is out"),
        )
    }

    pub fn version_only(&self, version: Version) -> String {
        self.say(format!("Версия {version}"), format!("Version {version}"))
    }

    /// The version on the card, with the day it was built when that is known.
    pub fn version(&self, build: &Build) -> String {
        let version = build.version;
        match &build.built {
            None => self.version_only(version),
            Some(day) => self.say(
                format!("Версия {version} · сборка {}", russian_day(day)),
                format!("Version {version} · built {day}"),
            ),
        }
    }

    /// After the version: a newer one is out. The number is told apart, it is drawn in the colour of the game.
    pub fn out(&self) -> &'static str {
        match self.lang {
            Lang::Ru => "вышла",
            Lang::En => "new:",
        }
    }

    pub fn loading(&self, version: Version, percent: u8) -> String {
        self.say(
            format!("Устанавливается {version}: {percent}%"),
            format!("Installing {version}: {percent}%"),
        )
    }

    pub fn for_newer_launcher(&self, version: Version) -> String {
        self.say(
            format!("для {version} нужен новый лаунчер"),
            format!("{version} needs a newer launcher"),
        )
    }

    pub fn back_to(&self, version: Version) -> String {
        self.say(
            format!("Вернуть версию {version}"),
            format!("Go back to version {version}"),
        )
    }

    pub fn not_open(&self, why: Why) -> String {
        let why = self.why(why);
        self.say(
            format!("Лаунчер не открылся: {why}."),
            format!("The launcher did not open: {why}."),
        )
    }

    pub fn not_opened(&self, why: Why) -> String {
        let why = self.why(why);
        self.say(
            format!("Лаунчер установлен, но не открылся: {why}."),
            format!("The launcher is installed but did not open: {why}."),
        )
    }

    pub fn setup_update(&self, have: Version, own: Version) -> String {
        self.say(
            format!("Обновление с {have} до {own}."),
            format!("Update from {have} to {own}."),
        )
    }

    pub fn is_back(&self, version: Version) -> String {
        self.say(
            format!("Снова версия {version}. Новые сохранения она может не увидеть; при смене версии они копируются."),
            format!("Version {version} again. It may not see newer saves; they are copied when the version changes."),
        )
    }

    pub fn wrong_folder(&self, file: &str) -> String {
        self.say(
            format!("В этой папке не та игра: нет {file}"),
            format!("Not the original game: {file} is missing"),
        )
    }

    /// The end of a line that says what did not work.
    pub fn why(&self, why: Why) -> String {
        let (ru, en) = match why {
            Why::Gone => ("нет файла или папки", "a file or folder is missing"),
            Why::Denied => return self.denied.to_owned(),
            Why::Blocked => return self.blocked.to_owned(),
            Why::Busy => ("файл занят", "the file is in use"),
            Why::DiskFull => ("на диске нет места", "the disk is full"),
            Why::Taken => ("такое имя уже занято", "the name is taken already"),
            Why::Other(None) => ("неизвестная ошибка", "unknown error"),
            Why::Other(Some(code)) => {
                let whose = match self.system {
                    System::Windows => "Windows",
                    System::Linux => "Linux",
                    System::Mac => "macOS",
                };
                return self.say(
                    format!("ошибка {whose} {code}"),
                    format!("{whose} error {code}"),
                );
            }
        };
        self.say(ru.to_owned(), en.to_owned())
    }

    pub fn not_started(&self, why: Why) -> String {
        let why = self.why(why);
        self.say(
            format!("Игра не запустилась: {why}"),
            format!("The game did not start: {why}"),
        )
    }

    pub fn save(&self, name: &str) -> String {
        self.say(format!("Сохранение «{name}»"), format!("Save “{name}”"))
    }

    pub fn no_room(&self, bytes: u64) -> String {
        let size = self.size(bytes);
        self.say(
            format!("Не хватает места на диске: нужно {size}"),
            format!("Not enough room on the disk: {size} needed"),
        )
    }

    /// `12 КБ`, `1,4 МБ`, `3,4 ГБ`: what a file takes, a small one a kilobyte at least.
    pub fn size(&self, bytes: u64) -> String {
        const KB: u64 = 1024;
        if bytes < 1000 * KB {
            let kb = bytes.div_ceil(KB).max(1);
            return self.say(format!("{kb} КБ"), format!("{kb} KB"));
        }
        let (unit, ru, en) = match bytes < 1000 * KB * KB {
            true => (KB * KB, "МБ", "MB"),
            false => (KB * KB * KB, "ГБ", "GB"),
        };
        let tenths = bytes.saturating_mul(10).div_ceil(unit);
        let (whole, rest) = (tenths / 10, tenths % 10);
        self.say(
            format!("{whole},{rest} {ru}"),
            format!("{whole}.{rest} {en}"),
        )
    }
}

/// `2026-12-27` as it is written in Russian, `27.12.2026`; anything else as it is.
fn russian_day(day: &str) -> String {
    match day.split('-').collect::<Vec<_>>()[..] {
        [year, month, day] => format!("{day}.{month}.{year}"),
        _ => day.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::card::tests::{ready, version};

    fn cyrillic(text: &str) -> bool {
        text.chars()
            .any(|c| ('а'..='я').contains(&c) || ('А'..='Я').contains(&c))
    }

    #[test]
    fn every_word_is_in_its_own_language() {
        for (name, ru, en) in ALL {
            assert!(cyrillic(ru), "{name}: {ru:?} is not Russian");
            assert!(
                !cyrillic(en) && !en.is_empty(),
                "{name}: {en:?} is not English"
            );
        }
    }

    #[test]
    fn each_system_is_called_by_its_name() {
        for (at, system) in System::ALL.into_iter().enumerate() {
            for lang in [Lang::Ru, Lang::En] {
                let words = Words::on(system, lang);
                assert_eq!((words.system, words.lang), (system, lang));
                let told = [words.why(Why::Denied), words.why(Why::Other(Some(5)))].concat();
                let names = ["Windows", "Linux", "macOS"];
                assert!(told.contains(names[at]), "{told}");
                for (other, name) in names.iter().enumerate() {
                    assert!(other == at || !told.contains(name), "{told}");
                }
            }
        }
    }

    #[test]
    fn a_build_is_told_by_its_day() {
        let mut build = ready().build.unwrap();
        assert_eq!(Words::of(Lang::Ru).version(&build), "Версия 0.3.0");
        build.built = Some("2026-12-27".to_owned());
        assert_eq!(
            Words::of(Lang::Ru).version(&build),
            "Версия 0.3.0 · сборка 27.12.2026"
        );
        assert_eq!(
            Words::of(Lang::En).version(&build),
            "Version 0.3.0 · built 2026-12-27"
        );
    }

    #[test]
    fn sizes_are_told_in_the_manner_of_the_language() {
        let (ru, en) = (Words::of(Lang::Ru), Words::of(Lang::En));
        assert_eq!(
            (ru.size(0), ru.size(12 * 1024)),
            ("1 КБ".into(), "12 КБ".into())
        );
        assert_eq!(ru.size(1_468_006), "1,4 МБ");
        assert_eq!(en.size(1_468_006), "1.4 MB");
        assert_eq!(ru.size(3_600_000_000), "3,4 ГБ");
        assert_eq!(en.size(3_600_000_000), "3.4 GB");
        assert_eq!(en.update_to(version("0.3.1")), "Update to 0.3.1");
    }
}
