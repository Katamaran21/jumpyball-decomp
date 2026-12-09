const canvas = document.querySelector("#game");
const status = document.querySelector("#status");
const help = document.querySelector("#help");
const jump = document.querySelector("#jump");
const context = canvas.getContext("2d", { alpha: false });
const image = context.createImageData(canvas.width, canvas.height);
image.data.fill(255);
const keys = new Map(Object.entries({
    ArrowLeft: 0, KeyA: 0, ArrowRight: 1, KeyD: 1, ArrowUp: 2, KeyW: 2,
    ArrowDown: 3, KeyS: 3, Space: 4, Enter: 5, Escape: 6, F2: 8,
    KeyP: 9, KeyR: 10, KeyM: 11, ControlLeft: 12, ControlRight: 12,
    ShiftLeft: 13, ShiftRight: 13,
}));
const pressed = new Map();
const runButtons = document.querySelectorAll("[data-run]");
const flightButtons = document.querySelectorAll("[data-flight]");
let wasm, lookX = 0, lookY = 0, drag = null, previous = 0, flags = -1;
let audio, gain, nextAudio = 0;
const effects = [];
const audioFrames = 2048;

function unlockAudio() {
    if (!audio) {
        const Audio = window.AudioContext || window.webkitAudioContext;
        if (!Audio) return;
        audio = new Audio();
        gain = audio.createGain();
        gain.connect(audio.destination);
        wasm.jb_audio_start(audio.sampleRate);
        for (const [index, name] of ["sblam.wav", "smenu.wav"].entries()) {
            fetch(name).then(response => response.arrayBuffer())
                .then(bytes => audio.decodeAudioData(bytes))
                .then(buffer => { effects[index] = buffer; }).catch(() => {});
        }
    }
    if (audio.state === "suspended") audio.resume().catch(() => {});
}

function play(buffer, at) {
    const source = audio.createBufferSource();
    source.buffer = buffer;
    source.connect(gain);
    source.start(at);
}

function scheduleAudio() {
    const sounds = wasm.jb_sounds();
    if (audio?.state !== "running") return;
    const now = audio.currentTime;
    gain.gain.value = wasm.jb_volume();
    for (const [index, buffer] of effects.entries()) {
        if (buffer && (sounds & (1 << index))) play(buffer, now);
    }
    if (nextAudio < now) nextAudio = now + 0.025;
    while (nextAudio < now + 0.10) {
        const address = wasm.jb_audio_render();
        const samples = new Float32Array(wasm.memory.buffer, address, audioFrames * 2);
        const buffer = audio.createBuffer(2, audioFrames, audio.sampleRate);
        for (let channel = 0; channel < 2; channel++) {
            const output = buffer.getChannelData(channel);
            for (let index = 0; index < audioFrames; index++) output[index] = samples[index * 2 + channel];
        }
        play(buffer, nextAudio);
        nextAudio += buffer.duration;
    }
}

function syncControls() {
    const current = wasm.jb_flags();
    if (flags === current) return;
    const flying = (current & 2) !== 0;
    for (const button of runButtons) button.hidden = !(current & 1);
    for (const button of flightButtons) button.hidden = !flying;
    jump.textContent = flying ? "↑ Altitude" : "Jump / OK";
    if (current & 8) help.open = true;
    if (!flying && document.pointerLockElement === canvas) document.exitPointerLock();
    flags = current;
}

function send(key) {
    wasm.jb_key(key);
    syncControls();
}

function frame(time) {
    let mask = 0;
    for (const key of pressed.values()) mask |= 1 << key;
    const address = wasm.jb_frame(previous ? (time - previous) / 1000 : 0, mask, lookX, lookY);
    previous = time;
    lookX = lookY = 0;
    const pixels = new Uint8Array(wasm.memory.buffer, address, canvas.width * canvas.height * 3);
    for (let source = 0, destination = 0; source < pixels.length; source += 3, destination += 4) {
        image.data[destination] = pixels[source];
        image.data[destination + 1] = pixels[source + 1];
        image.data[destination + 2] = pixels[source + 2];
    }
    context.putImageData(image, 0, 0);
    syncControls();
    scheduleAudio();
    requestAnimationFrame(frame);
}

function bindControls() {
    window.addEventListener("keydown", event => {
        const cheat = event.code === "KeyC" && event.ctrlKey && event.shiftKey;
        const key = cheat ? 7 : keys.get(event.code);
        if (key === undefined || event.altKey || event.metaKey) return;
        event.preventDefault();
        if (!event.repeat) {
            unlockAudio();
            pressed.set(event.code, key);
            send(key);
        }
    });
    window.addEventListener("keyup", event => { pressed.delete(event.code); });
    const clearInput = () => { pressed.clear(); drag = null; previous = 0; lookX = lookY = 0; };
    window.addEventListener("blur", clearInput);
    document.addEventListener("visibilitychange", () => {
        clearInput();
        if (document.hidden) audio?.suspend().catch(() => {});
    });
    for (const button of document.querySelectorAll("[data-key]")) {
        button.addEventListener("pointerdown", event => {
            if (event.button !== 0) return;
            event.preventDefault();
            unlockAudio();
            button.setPointerCapture(event.pointerId);
            pressed.set(event.pointerId, Number(button.dataset.key));
            send(Number(button.dataset.key));
        });
        for (const type of ["pointerup", "pointercancel", "lostpointercapture"]) {
            button.addEventListener(type, event => { pressed.delete(event.pointerId); });
        }
    }
    canvas.addEventListener("pointerdown", event => {
        unlockAudio();
        if (!(flags & 2)) return;
        canvas.setPointerCapture(event.pointerId);
        drag = { id: event.pointerId, x: event.clientX, y: event.clientY };
        if (event.pointerType === "mouse") canvas.requestPointerLock?.()?.catch(() => {});
    });
    canvas.addEventListener("pointermove", event => {
        if (!(flags & 2)) return;
        if (document.pointerLockElement === canvas) {
            lookX += event.movementX;
            lookY += event.movementY;
        } else if (drag?.id === event.pointerId) {
            lookX += event.clientX - drag.x;
            lookY += event.clientY - drag.y;
            drag.x = event.clientX;
            drag.y = event.clientY;
        }
    });
    canvas.addEventListener("lostpointercapture", () => { drag = null; });
    window.jumpyballBack = () => {
        if (!(flags & 1) && !(flags & 8)) return false;
        send(6);
        return true;
    };
}

async function start() {
    const response = await fetch("jumpyball_3d.wasm");
    if (!response.ok) throw new Error(`Wasm download failed (${response.status})`);
    const { instance } = await WebAssembly.instantiate(await response.arrayBuffer(), {});
    wasm = instance.exports;
    const level = Number(new URLSearchParams(location.search).get("level"));
    if (!wasm.jb_start(level)) throw new Error("Could not start the 3D engine");
    status.hidden = true;
    bindControls();
    syncControls();
    requestAnimationFrame(frame);
}

start().catch(error => { status.textContent = `${error.message}. Open this page from an HTTP server.`; });
