//! All the words of the launcher, in both languages: a word that lacks one of them does not compile.

use crate::build::{Build, Version};
use crate::port::Lang;

macro_rules! words {
    ($($name:ident: $ru:literal, $en:literal;)*) => {
        #[derive(Debug)]
        pub struct Words {
            lang: Lang,
            $(pub $name: &'static str,)*
        }

        static RU: Words = Words { lang: Lang::Ru, $($name: $ru,)* };
        static EN: Words = Words { lang: Lang::En, $($name: $en,)* };

        #[cfg(test)]
        const ALL: &[(&str, &str, &str)] = &[$((stringify!($name), $ru, $en),)*];
    };
}

words! {
    // the bar on top
    brand: "ЛАУНЧЕР", "LAUNCHER";
    games: "Игры", "Games";
    news: "Новости", "News";
    feedback: "Отзыв", "Feedback";
    settings: "Настройки", "Settings";
    update_own: "Обновить лаунчер", "Update launcher";
    minimise: "Свернуть", "Minimise";
    maximise: "Развернуть", "Maximise";
    restore: "Вернуть размер", "Restore";
    close: "Закрыть", "Close";

    // the page of games
    my_games: "Мои игры", "My games";
    fresh: "Что нового", "What's new";
    whats_new: "что нового", "what's new";
    next: "Следующий ремейк", "Next remake";
    soon: "СКОРО", "SOON";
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
    not_installed: "Самой игры рядом с лаунчером пока нет", "The game itself is not here yet";
    unchecked: "обновления не проверены", "updates not checked";
    crashed: "Игра закрылась с ошибкой", "The game closed with an error";
    not_loaded: "Связь оборвалась. Проверьте интернет.", "The connection broke off. Check your network.";
    log: "журнал", "log";

    // the menu of the card
    original: "Оригинал", "Original";
    original_folder: "Папка оригинала", "Original's folder";
    saves_folder: "Папка сохранений", "Saves folder";
    another_folder: "Указать другую папку…", "Choose another folder…";
    game_logs: "Журнал двух последних запусков", "Log of the last two runs";
    game_log: "Журнал игры", "Game log";

    // feedback
    feedback_note: "Отправлять отсюда пока некуда: отзыв сохранится в папку, её можно переслать автору.", "It cannot be sent from here yet: it is saved to a folder you can pass on to the author.";
    bug: "Ошибка", "Bug";
    idea: "Идея", "Idea";
    translation: "Перевод", "Translation";
    what_happened: "Что случилось", "What happened";
    what_idea: "Что предложить", "What do you suggest";
    what_translation: "Где и что не так", "Where and what is wrong";
    contact: "Как с вами связаться (по желанию)", "How to reach you (optional)";
    contact_hint: "почта, Telegram или Discord — если нужен ответ", "e-mail, Telegram or Discord, if you want an answer";
    attach: "Приложить", "Attach";
    nothing_to_attach: "Журнала и сохранений пока нет: игра ещё не запускалась.", "No log and no saves yet: the game has not been started.";
    view: "Посмотреть", "View";
    anonymous: "Имя пользователя Windows из журнала убирается.", "Your Windows user name is taken out of the log.";
    save_to_file: "Сохранить в файл", "Save to file";
    saved: "Отзыв сохранён", "Feedback saved";
    open_folder: "Открыть папку", "Open folder";

    // the letter that is saved
    letter_contact: "Как связаться", "Contact";
    letter_game: "Игра", "Game";
    letter_launcher: "Лаунчер", "Launcher";
    letter_system: "Система", "System";

    // settings
    launcher_folder: "Папка лаунчера", "Launcher's folder";
    launcher_version: "Версия лаунчера", "Launcher version";
    not_chosen: "не найдена", "not found";
    change: "Изменить", "Change";
    open: "Открыть", "Open";
    done: "Готово", "Done";

    // thanks
    thanks: "Благодарности", "Credits";
    back: "← К играм", "← To the games";
    origin: "ОРИГИНАЛЬНАЯ ИГРА", "THE ORIGINAL GAME";
    helpers: "РАБОТЫ ДРУГИХ АВТОРОВ", "WORK OF OTHERS";
    programs: "ПРОГРАММЫ", "SOFTWARE";
    window_of: "окно лаунчера", "the launcher's window";

    // what did not work
    not_saved: "Отзыв не сохранился", "The feedback was not saved";
    not_shown: "Не открылось", "Could not open";
    no_log: "Журнала пока нет: игра ещё не запускалась", "No log yet: the game has not been started";
    not_kept: "Настройки не сохранились", "The settings were not saved";
}

impl Words {
    pub fn of(lang: Lang) -> &'static Words {
        match lang {
            Lang::Ru => &RU,
            Lang::En => &EN,
        }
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
            format!("Загружается {version}: {percent}%"),
            format!("Loading {version}: {percent}%"),
        )
    }

    pub fn wrong_folder(&self, file: &str) -> String {
        self.say(
            format!("В этой папке не та игра: нет {file}"),
            format!("Not the game's folder: no {file}"),
        )
    }

    pub fn not_started(&self, why: &str) -> String {
        self.say(
            format!("Игра не запустилась: {why}"),
            format!("The game did not start: {why}"),
        )
    }

    pub fn save(&self, name: &str) -> String {
        self.say(format!("Сохранение «{name}»"), format!("Save “{name}”"))
    }

    pub fn folder_of(&self, game: &str) -> String {
        self.say(format!("Папка {game}"), format!("{game} folder"))
    }

    /// `12 КБ`, `1,4 МБ`: what a file takes, a small one a kilobyte at least.
    pub fn size(&self, bytes: u64) -> String {
        const KB: u64 = 1024;
        if bytes < 1000 * KB {
            let kb = bytes.div_ceil(KB).max(1);
            return self.say(format!("{kb} КБ"), format!("{kb} KB"));
        }
        let tenths = (bytes * 10).div_ceil(KB * KB);
        let (whole, rest) = (tenths / 10, tenths % 10);
        self.say(format!("{whole},{rest} МБ"), format!("{whole}.{rest} MB"))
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
        assert_eq!(en.update_to(version("0.3.1")), "Update to 0.3.1");
    }
}
