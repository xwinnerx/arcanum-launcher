// The script of the table at an address on this computer, answering as Google does: for the test of the launcher that sends to it. It
// writes its address first; `/table` tells what is in the table.

import { createServer } from "node:http";

import { google } from "./google.mjs";

const world = google();
world.setUp();
let said = "";

const server = createServer((request, response) => {
  const chunks = [];
  request.on("data", (chunk) => chunks.push(chunk));
  request.on("end", () => {
    if (request.method === "POST") {
      const form = new URLSearchParams(Buffer.concat(chunks).toString("utf8"));
      said = world.post(Object.fromEntries(form));
      // the answer lies at another address, which is asked with GET
      response.writeHead(302, { location: `http://${request.headers.host}/echo` });
      return response.end("<HTML>Moved Temporarily</HTML>");
    }
    response.end(request.url === "/table" ? told() : said);
  });
});

function told() {
  const sheet = world.sheet();
  const rows = [];
  for (let at = 2; at <= sheet.getLastRow(); at++) rows.push(sheet.row(at).join(" | "));
  const files = world.disk.all.flatMap((folder) => folder.files.map((file) => `${folder.name}/${file.name}: ${file.text}`));
  return [...rows, ...files].join("\n");
}

server.listen(0, "127.0.0.1", () => console.log(`http://127.0.0.1:${server.address().port}/`));
