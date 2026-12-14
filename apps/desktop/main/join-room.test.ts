import assert from "node:assert/strict";
import { test } from "node:test";

import { joinOrigins, joinQuery, normalizeJoinLink, parseJoinLink } from "./join-room";

test("parses a full room link and the short form", () => {
  assert.deepEqual(parseJoinLink("http://192.168.1.5:8000/?room=ab12cd&host=192.168.1.5:8000"), {
    room: "AB12CD",
    host: "192.168.1.5:8000",
  });
  assert.deepEqual(parseJoinLink("  ab12cd@tower.local:9001 "), {
    room: "AB12CD",
    host: "tower.local:9001",
  });
});

test("rejects anything that is not a room link", () => {
  for (const bad of [
    "",
    null,
    undefined,
    "hello",
    "abc@host",
    "ab@no-port",
    "abc@host:0",
    "abc@host:99999",
    "abc@host:12a",
    "abc@host:80/path",
    "a@host:80",
    "toolongcodexx@host:80",
  ]) {
    assert.equal(parseJoinLink(bad), null, String(bad));
  }
  // A URL without the room query is not a join link either.
  assert.equal(parseJoinLink("http://example.com:8000/"), null);
});

test("stores the normalized form", () => {
  assert.equal(normalizeJoinLink("ab12cd@HOST.local:80"), "AB12CD@HOST.local:80");
  assert.equal(normalizeJoinLink("nonsense"), null);
});

test("adds only the joined host's origins to the policy", () => {
  assert.deepEqual(joinOrigins("192.168.1.5:8000"), ["http://192.168.1.5:8000", "ws://192.168.1.5:8000"]);
  assert.deepEqual(joinOrigins("tower.local:9001"), ["http://tower.local:9001", "ws://tower.local:9001"]);
  assert.deepEqual(joinOrigins("play.example.com:443"), [
    "https://play.example.com:443",
    "wss://play.example.com:443",
  ]);
  // A bad host widens nothing.
  assert.deepEqual(joinOrigins("evil;http://x"), []);
  assert.deepEqual(joinOrigins(null), []);
});

test("turns a stored link into the renderer query", () => {
  assert.deepEqual(joinQuery("AB12CD@192.168.1.5:8000"), { room: "AB12CD", host: "192.168.1.5:8000" });
  assert.deepEqual(joinQuery(null), {});
  assert.deepEqual(joinQuery("garbage"), {});
});
