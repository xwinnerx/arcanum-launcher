// The table of feedback: a script of a Google table that takes what the launcher sends. How it is set up is in docs/feedback.md, why it is
// so in docs/adr/0009. The owner copies the whole file into the editor of scripts of the table and runs `setUp` once.

/** So many pieces of feedback a day are taken, with so many bytes of files: anyone can send, and the disk is the owner's. */
const MOST_A_DAY = 200;
const BYTES_A_DAY = 500 * 1024 * 1024;
/** So much of the disk is left to the owner: a full one takes no mail either. */
const LEFT_FREE = 2 * 1024 * 1024 * 1024;
/** At most so many letters a day go to the owner: half of the 100 people a day that Google lets a free account write to. */
const LETTERS_A_DAY = 50;
/** A text is cut at this length: it stays below the 50 000 letters that a cell holds. */
const LONGEST = 40000;

const COLUMNS = ["№", "Дата", "Статус", "Тип", "Текст", "Контакт", "Версия игры", "Лаунчер", "Система", "Сбой", "Файлы", "Заметка"];
const WIDTHS = [50, 130, 110, 90, 420, 180, 160, 80, 150, 180, 160, 260];
const STATES = ["новый", "в работе", "исправлено", "не повторяется", "повтор", "отклонено"];
const KINDS = { bug: "ошибка", idea: "идея", translation: "перевод" };
/** What may lie beside the words, how it is called on the disk, and how long it may be: the launcher sends nothing longer. */
const FILES = {
  log: { name: "game.log", most: 4 * 1024 * 1024 },
  log_before: { name: "game-before.log", most: 4 * 1024 * 1024 },
  launcher_log: { name: "launcher.log", most: 4 * 1024 * 1024 },
  launcher_log_before: { name: "launcher-before.log", most: 4 * 1024 * 1024 },
  save: { name: "save.json", most: 8 * 1024 * 1024 },
};
const SHEET = "Отзывы";

/** Run once from the editor; a second time does no harm. */
function setUp() {
  const table = SpreadsheetApp.getActiveSpreadsheet();
  const keep = PropertiesService.getScriptProperties();
  let sheet = table.getSheetByName(SHEET);
  if (!sheet) {
    // the empty sheet of a new table will do
    const first = table.getSheets()[0];
    sheet = first.getLastRow() === 0 ? first.setName(SHEET) : table.insertSheet(SHEET);
  }
  sheet.getRange(1, 1, 1, COLUMNS.length).setValues([COLUMNS]).setFontWeight("bold");
  sheet.setFrozenRows(1);
  WIDTHS.forEach((width, at) => sheet.setColumnWidth(at + 1, width));
  offerStates(sheet);
  if (!sheet.getFilter()) {
    sheet.getRange(1, 1, sheet.getMaxRows(), COLUMNS.length).createFilter();
  }
  if (!keep.getProperty("folder")) {
    keep.setProperty("folder", DriveApp.createFolder(`${table.getName()}: файлы отзывов`).getId());
  }
  keep.setProperty("table", table.getId());
  keep.setProperty("mail", Session.getEffectiveUser().getEmail());
  table.toast("Таблица готова. Теперь её можно опубликовать как веб-приложение.");
}

/** The states to choose from, in all the rows there are. */
function offerStates(sheet) {
  const states = SpreadsheetApp.newDataValidation().requireValueInList(STATES, true).build();
  sheet.getRange(2, COLUMNS.indexOf("Статус") + 1, sheet.getMaxRows() - 1, 1).setDataValidation(states);
}

/** Who opens the address in a browser sees that it is there, and nothing more. */
function doGet() {
  return ContentService.createTextOutput("Winner Remake: feedback is taken here.");
}

/** The launcher understands `taken <number>`, `full` for all that waits, and `failed` and `wrong` for this one; at any other word it takes
 * this for something that is not the table. What was not taken it keeps, and sends when it is opened again. */
function doPost(e) {
  let said;
  try {
    said = take((e && e.parameter) || {});
  } catch (error) {
    console.error(error);
    said = "failed";
  }
  return ContentService.createTextOutput(said);
}

function take(sent) {
  const text = String(sent.text || "").trim();
  const id = String(sent.id || "");
  if (sent.form !== "1" || !text || !Object.hasOwn(KINDS, sent.kind) || !/^[0-9a-f]{16,64}$/.test(id)) {
    return "wrong";
  }
  const names = Object.keys(FILES).filter((name) => sent[name]);
  // three bytes are four letters
  const long = (name) => Math.floor((sent[name].length * 3) / 4);
  if (names.some((name) => long(name) > FILES[name].most + 2)) {
    return "wrong";
  }
  const bytes = names.reduce((all, name) => all + long(name), 0);

  const lock = LockService.getScriptLock();
  lock.waitLock(25000);
  try {
    const keep = PropertiesService.getScriptProperties();
    const sheet = SpreadsheetApp.openById(keep.getProperty("table")).getSheetByName(SHEET);
    const rows = sheet.getLastRow() - 1;
    const numbers = rows > 0 ? sheet.getRange(2, 1, rows, 1) : null;
    // it came before, and the launcher did not hear the answer
    const known = numbers ? numbers.getNotes().findIndex(([note]) => note === id) : -1;
    if (known >= 0) {
      return `taken ${numbers.getValues()[known][0]}`;
    }

    const today = dayOf(keep);
    if (today.count >= MOST_A_DAY || today.bytes + bytes > BYTES_A_DAY || (bytes && !hasRoom(bytes))) {
      return "full";
    }
    // counted before it is written down: what breaks off counts too, or it could fill the disk
    today.count += 1;
    today.bytes += bytes;
    keep.setProperty("today", JSON.stringify(today));
    // the owner may have sorted the table, or thrown rows away
    const used = numbers ? numbers.getValues().map(([number]) => Number(number) || 0) : [];
    const number = Math.max(Number(keep.getProperty("last")) || 0, ...used) + 1;

    const files = names.map((name) => ({ name: FILES[name].name, bytes: Utilities.base64DecodeWebSafe(sent[name]) }));
    const folder = files.length ? put(keep, number, files) : null;
    try {
      write(sheet, number, id, text, sent, folder ? folder.getUrl() : "");
    } catch (error) {
      // it will come again, with its files
      if (folder) {
        folder.setTrashed(true);
      }
      throw error;
    }
    keep.setProperty("last", String(number));
    if (today.count <= LETTERS_A_DAY) {
      tell(keep, number, text, sent, folder);
    }
    return `taken ${number}`;
  } finally {
    lock.releaseLock();
  }
}

/** What came today; from midnight on it is counted anew. */
function dayOf(keep) {
  const day = Utilities.formatDate(new Date(), Session.getScriptTimeZone(), "yyyy-MM-dd");
  const before = JSON.parse(keep.getProperty("today") || "{}");
  return before.day === day ? before : { day, count: 0, bytes: 0 };
}

function hasRoom(bytes) {
  return DriveApp.getStorageLimit() - DriveApp.getStorageUsed() - bytes > LEFT_FREE;
}

function put(keep, number, files) {
  const folder = DriveApp.getFolderById(keep.getProperty("folder")).createFolder(String(number).padStart(4, "0"));
  try {
    files.forEach((file) => folder.createFile(Utilities.newBlob(file.bytes, "text/plain", file.name)));
  } catch (error) {
    folder.setTrashed(true);
    throw error;
  }
  return folder;
}

function write(sheet, number, id, text, sent, link) {
  const version = [sent.version, sent.built && `сборка ${dotted(sent.built)}`].filter(Boolean).join(", ");
  const words = [KINDS[sent.kind], text, sent.contact, version, sent.launcher, sent.system, sent.crash].map(plain);
  const note = sent.left_out ? plain(`Не поместилось: ${sent.left_out}`) : "";
  const at = sheet.getLastRow() + 1;
  if (at > sheet.getMaxRows()) {
    sheet.insertRowsAfter(sheet.getMaxRows(), 200);
    offerStates(sheet);
  }
  // as text: a version like 0.1.5 would be taken for a date
  sheet.getRange(at, 4, 1, words.length).setNumberFormat("@");
  sheet.getRange(at, COLUMNS.length, 1, 1).setNumberFormat("@");
  sheet.getRange(at, 2, 1, 1).setNumberFormat("dd.mm.yyyy hh:mm");
  // first: below the last row a note is not looked at, and a row without it would be written twice
  sheet.getRange(at, 1, 1, 1).setNote(id);
  const row = sheet.getRange(at, 1, 1, COLUMNS.length);
  row.setValues([[number, new Date(), STATES[0], ...words, link, note]]).setVerticalAlignment("top").setWrap(true);
  // Google writes later than it is told to: the next one, or an error, would come before that
  SpreadsheetApp.flush();
}

/** The words of a stranger as words: what begins like a formula would be one, even in a cell for text. */
function plain(value) {
  const text = String(value || "").trim().slice(0, LONGEST);
  return /^[=+]/.test(text) ? ` ${text}` : text;
}

function dotted(day) {
  return String(day).split("-").reverse().join(".");
}

/** A letter to the owner. Without it the feedback is in the table all the same. */
function tell(keep, number, text, sent, folder) {
  const mail = keep.getProperty("mail");
  if (!mail) {
    return;
  }
  const lines = [text.slice(0, LONGEST), ""];
  if (sent.contact) {
    lines.push(`Контакт: ${plain(sent.contact)}`);
  }
  lines.push(`Игра ${plain(sent.version) || "не установлена"}, лаунчер ${plain(sent.launcher)}, ${plain(sent.system)}`);
  if (sent.crash) {
    lines.push(`Сбой: ${plain(sent.crash)}`);
  }
  if (folder) {
    lines.push(`Файлы: ${folder.getUrl()}`);
  }
  lines.push(`Таблица: https://docs.google.com/spreadsheets/d/${keep.getProperty("table")}`);
  try {
    MailApp.sendEmail(mail, `Отзыв № ${number}: ${KINDS[sent.kind]}`, lines.join("\n"));
  } catch (error) {
    console.warn(error);
  }
}
