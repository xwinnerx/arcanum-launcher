// Signs the list of a release, as `cargo xtask sign` does. It is run where the key is: that job has the right to publish too, so nothing
// is built or run there that was not written in this project or came with GitHub's own computer.
//
//     RELEASE_KEY=… node .github/sign.mjs <whose> <list> <the public keys>

import { createPrivateKey, createPublicKey, sign } from "node:crypto";
import { readFileSync, writeFileSync } from "node:fs";

const MARK = "# signed: ";
const [of, file, keys] = process.argv.slice(2);

const secret = (process.env.RELEASE_KEY ?? "").trim();
if (!/^[0-9a-f]{64}$/i.test(secret)) {
  throw new Error("the secret RELEASE_KEY is not 64 digits");
}
// how the 32 bytes of an Ed25519 key are wrapped (RFC 8410)
const der = Buffer.from("302e020100300506032b657004220420" + secret, "hex");
const key = createPrivateKey({ key: der, format: "der", type: "pkcs8" });

// the launcher would refuse it, and no one would learn why
const open = createPublicKey(key).export({ format: "der", type: "spki" }).subarray(-32).toString("hex");
if (!readFileSync(keys, "utf8").toLowerCase().split(/\s+/).includes(open)) {
  throw new Error(`RELEASE_KEY is not the key in ${keys}`);
}

let list = readFileSync(file, "utf8");
if (list.startsWith(MARK)) {
  list = list.slice(list.indexOf("\n") + 1);
}
const signature = sign(null, Buffer.from(`versions of ${of}\n${list}`), key).toString("hex");
writeFileSync(file, `${MARK}${signature}\n${list}`);
console.log(`${file}: signed`);
