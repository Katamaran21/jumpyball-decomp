import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { test } from "node:test";

const bytes = await readFile(new URL("../dist/web/jumpyball_3d.wasm", import.meta.url));
const { instance } = await WebAssembly.instantiate(bytes, {});
const engine = instance.exports;

function frame() {
    const address = engine.jb_frame(1 / 60, 0, 0, 0);
    assert.ok(address > 0);
    const pixels = new Uint8Array(engine.memory.buffer, address, 240 * 320 * 3);
    assert.ok(pixels.some(pixel => pixel !== pixels[0]));
    return Buffer.from(pixels);
}

test("the standalone Wasm engine draws the menu and each original 3D course", () => {
    assert.equal(engine.jb_start(0), 1);
    assert.equal(engine.jb_flags() & 1, 0);
    const menu = frame();
    for (const level of [1, 2, 3]) {
        assert.equal(engine.jb_start(level), 1);
        assert.equal(engine.jb_flags() & 1, 1);
        assert.notDeepEqual(frame(), menu);
    }
});

test("flight, cheats, and music work without a graphics driver", () => {
    assert.equal(engine.jb_start(1), 1);
    engine.jb_key(8);
    assert.equal(engine.jb_flags() & 2, 2);
    frame();
    engine.jb_key(7);
    assert.equal(engine.jb_flags() & 2, 0);
    frame();
    engine.jb_key(6);
    assert.equal(engine.jb_flags() & 2, 2);
    engine.jb_audio_start(48000);
    const audio = engine.jb_audio_render();
    assert.ok(audio > 0);
    const samples = new Float32Array(engine.memory.buffer, audio, 2048 * 2);
    assert.ok(samples.every(Number.isFinite));
    assert.ok(samples.some(sample => sample !== 0));
});
