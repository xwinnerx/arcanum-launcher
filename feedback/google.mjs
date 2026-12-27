// As much of Google as the script of the table needs, in the memory of this computer: to try the script without an account.

import { readFileSync } from "node:fs";
import { createContext, runInContext } from "node:vm";

const column = (at) => String.fromCharCode(64 + at);

class Sheet {
  constructor(name) {
    Object.assign(this, { name, cells: new Map(), widths: {}, frozen: 0, filter: null, broken: false, rows: 1000, late: false });
  }
  cell(row, at) {
    const name = `${column(at)}${row}`;
    if (!this.cells.has(name)) this.cells.set(name, { value: "", note: "", format: "", row });
    return this.cells.get(name);
  }
  setName(name) {
    this.name = name;
    return this;
  }
  getLastRow() {
    return Math.max(0, ...[...this.cells.values()].filter((it) => it.value !== "").map((it) => it.row));
  }
  getMaxRows() {
    return this.rows;
  }
  insertRowsAfter(at, rows) {
    if (at !== this.rows) throw new Error("rows in the middle");
    this.rows += rows;
  }
  setFrozenRows(rows) {
    this.frozen = rows;
  }
  setColumnWidth(at, width) {
    this.widths[at] = width;
  }
  getFilter() {
    return this.filter;
  }
  getRange(row, at, rows, columns) {
    if (row < 1 || at < 1 || !(rows >= 1) || !(columns >= 1)) throw new Error("no such range");
    if (row + rows - 1 > this.rows) throw new Error("The coordinates of the range are outside the dimensions of the sheet.");
    const each = (deed) =>
      Array.from({ length: rows }, (_, r) => Array.from({ length: columns }, (_, c) => deed(this.cell(row + r, at + c), r, c)));
    const range = {
      getValues: () => each((cell) => cell.value),
      getNotes: () => each((cell) => cell.note),
      setValues: (values) => {
        this.late = true;
        if (values.length !== rows || values.some((it) => it.length !== columns)) throw new Error("another number of cells");
        each((cell, r, c) => {
          const value = values[r][c];
          if (typeof value === "string" && value.length > 50000) throw new Error("too long for a cell");
          cell.value = value;
          cell.formula = typeof value === "string" && value.startsWith("=");
          // what looks like a date or a number becomes one, but in a cell for text
          cell.changed = typeof value === "string" && cell.format !== "@" && /^[\d.]+$/.test(value);
        });
        return range;
      },
      setNote: (note) => (each((cell) => (cell.note = note)), range),
      setNumberFormat: (format) => (each((cell) => (cell.format = format)), range),
      setDataValidation: (rule) => ((this.rule = { rule, at, row, rows }), range),
      createFilter: () => (this.filter = {}),
      setFontWeight: () => range,
      setVerticalAlignment: () => range,
      setWrap: () => range,
    };
    return range;
  }
  row(number) {
    return this.getRange(number, 1, 1, 12).getValues()[0];
  }
}

class Folder {
  constructor(disk, name) {
    Object.assign(this, { disk, name, id: `folder-${disk.all.length}`, folders: [], files: [], trashed: false });
    disk.all.push(this);
  }
  getId() {
    return this.id;
  }
  getUrl() {
    return `https://drive.google.com/drive/folders/${this.id}`;
  }
  createFolder(name) {
    const folder = new Folder(this.disk, name);
    this.folders.push(folder);
    return folder;
  }
  createFile(blob) {
    if (this.disk.full) throw new Error("the disk is full");
    this.files.push(blob);
  }
  setTrashed(trashed) {
    this.trashed = trashed;
  }
}

/** The script with a new table of its own. */
export function google() {
  const world = { room: 15 * 2 ** 30, sheets: [new Sheet("Лист1")], disk: { all: [], full: false }, letters: [], properties: {}, locked: 0, said: [], now: null };
  const table = {
    getSheetByName: (name) => world.sheets.find((it) => it.name === name) ?? null,
    getSheets: () => world.sheets,
    insertSheet: (name) => (world.sheets.push(new Sheet(name)), world.sheets.at(-1)),
    getName: () => "Winner Remake",
    getId: () => "table-1",
    toast: () => {},
  };
  const validation = { requireValueInList: (list) => ((validation.list = list), validation), build: () => validation.list };
  const keep = {
    getProperty: (name) => world.properties[name] ?? null,
    setProperty: (name, value) => void (world.properties[name] = String(value)),
    setProperties: (values) => void Object.assign(world.properties, values),
  };
  class Clock extends Date {
    constructor(...of) {
      super(...(of.length ? of : [world.now ?? Date.now()]));
    }
  }
  const services = {
    SpreadsheetApp: {
      getActiveSpreadsheet: () => table,
      openById: (id) => {
        if (id !== "table-1") throw new Error("no such table");
        return table;
      },
      newDataValidation: () => validation,
      // what fails, fails only now
      flush: () =>
        world.sheets.forEach((sheet) => {
          if (sheet.broken && sheet.late) {
            for (let at = 1; at <= 12; at++) sheet.cell(sheet.getLastRow(), at).value = "";
            throw new Error("Service Spreadsheets failed");
          }
          sheet.late = false;
        }),
    },
    DriveApp: {
      createFolder: (name) => new Folder(world.disk, name),
      getStorageLimit: () => world.room,
      getStorageUsed: () => 0,
      getFolderById: (id) => world.disk.all.find((it) => it.id === id),
    },
    PropertiesService: { getScriptProperties: () => keep },
    LockService: { getScriptLock: () => ({ waitLock: () => void (world.locked += 1), releaseLock: () => {
      world.locked -= 1;
      if (world.sheets.some((it) => it.late && !it.broken)) world.said.push("the next one would not see the last row");
    } }) },
    Session: { getEffectiveUser: () => ({ getEmail: () => "owner@example.com" }), getScriptTimeZone: () => "UTC" },
    Utilities: {
      base64DecodeWebSafe: (text) => {
        if (!/^[\w-]*={0,2}$/.test(text)) throw new Error("no base64");
        return [...Buffer.from(text, "base64url")];
      },
      newBlob: (bytes, type, name) => ({ bytes, type, name, text: Buffer.from(bytes).toString("utf8") }),
      formatDate: (date) => date.toISOString().slice(0, 10),
    },
    MailApp: {
      sendEmail: (to, subject, body) => {
        if (world.mute) throw new Error("Service invoked too many times for one day: email");
        world.letters.push({ to, subject, body });
      },
    },
    ContentService: { createTextOutput: (text) => text },
    console: { error: (e) => world.said.push(String(e)), warn: (e) => world.said.push(String(e)) },
    Date: Clock,
  };
  const context = createContext(services);
  runInContext(readFileSync(new URL("table.js", import.meta.url), "utf8"), context);
  world.setUp = () => runInContext("setUp()", context);
  world.post = (parameter) => ((context.event = { parameter }), runInContext("doPost(event)", context));
  world.log = () => world.said;
  world.get = () => runInContext("doGet()", context);
  world.sheet = () => table.getSheetByName("Отзывы");
  return world;
}
