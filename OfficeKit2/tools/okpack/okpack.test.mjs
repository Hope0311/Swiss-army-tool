import test from "node:test";
import assert from "node:assert/strict";
import { createZip, crc32 } from "./zip.mjs";
import { inflateRawSync } from "node:zlib";

test("crc32 matches the known value", () => {
  assert.equal(crc32(Buffer.from("123456789")), 0xcbf43926);
});

// read the zip back with a small reader, to prove the writer's structure is right
function readZip(buf) {
  const eocd = buf.lastIndexOf(Buffer.from([0x50, 0x4b, 0x05, 0x06]));
  const count = buf.readUInt16LE(eocd + 10);
  let p = buf.readUInt32LE(eocd + 16);
  const out = {};
  for (let i = 0; i < count; i++) {
    assert.equal(buf.readUInt32LE(p), 0x02014b50);
    const method = buf.readUInt16LE(p + 10);
    const crc = buf.readUInt32LE(p + 16);
    const csize = buf.readUInt32LE(p + 20);
    const usize = buf.readUInt32LE(p + 24);
    const nlen = buf.readUInt16LE(p + 28);
    const off = buf.readUInt32LE(p + 42);
    const name = buf.subarray(p + 46, p + 46 + nlen).toString("utf8");
    const lnlen = buf.readUInt16LE(off + 26);
    const data = buf.subarray(off + 30 + lnlen, off + 30 + lnlen + csize);
    const raw = method === 8 ? inflateRawSync(data) : data;
    assert.equal(raw.length, usize);
    assert.equal(crc32(raw), crc);
    out[name] = raw.toString("utf8");
    p += 46 + nlen;
  }
  return out;
}

test("a zip round-trips, keeps folders and unicode names, and is reproducible", () => {
  const files = [
    { name: "module.json", data: Buffer.from('{"id":"x"}') },
    { name: "assets/a.js", data: Buffer.from("console.log(1);\n".repeat(200)) },
    { name: "naïve/ファイル.txt", data: Buffer.from("hi") },
    { name: "empty.txt", data: Buffer.alloc(0) },
  ];
  const z = createZip(files);
  const back = readZip(z);
  assert.deepEqual(Object.keys(back), files.map((f) => f.name));
  assert.equal(back["module.json"], '{"id":"x"}');
  assert.equal(back["naïve/ファイル.txt"], "hi");
  assert.ok(z.length < 700, "repeated text should be compressed");
  assert.deepEqual(createZip(files), z, "same input, same bytes");
});
