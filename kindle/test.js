const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const test = require("node:test");
const vm = require("node:vm");

const html = fs.readFileSync(path.join(__dirname, "../dist/kindle/index.html"), "utf8");
const scripts = [...html.matchAll(/<script type="text\/javascript">([\s\S]*?)<\/script>/g)];
const context = vm.createContext({});
vm.runInContext(scripts[0][1], context);
const game = context.JumpyBall;
const tracks = JSON.parse(scripts[1][1].trim().slice("JumpyBall.mount(".length, -2)).map(game.decodeTrack);
const lanes = 16;

test("the standalone page embeds three original tracks", () => {
    assert.match(html, /src="data:image\/png;base64,/);
    assert.doesNotMatch(html, /@@[A-Z]+@@|<script[^>]+src=/);
    assert.equal(tracks.length, 3);
    for (const [index, track] of tracks.entries()) {
        assert.equal(track.road.length, 1020);
        assert.equal(track.checkpoints.length, [29, 11, 9][index]);
        assert.equal(track.road.filter(mask => mask === 0).length, [195, 318, 227][index]);
        assert.ok(track.road[0] & (1 << 8));
        for (const [row, lane] of track.checkpoints) {
            assert.ok(track.road[row] & (1 << lane));
        }
    }
});

test("rolling stops at a gap and a fall restores the last checkpoint", () => {
    const track = game.decodeTrack(["018001800100010000000100", [[1, 8]]]);
    const run = game.newRun(track);
    assert.equal(game.move(run, "left"), "move");
    assert.equal(run.lane, 7);
    assert.equal(game.move(run, "right"), "move");
    assert.equal(game.move(run, "forward"), "checkpoint");
    assert.equal(run.row, 3);
    assert.equal(game.move(run, "left"), "edge");
    assert.equal(game.move(run, "forward"), "fall");
    assert.equal(run.row, 1);
    assert.equal(run.lane, 8);
});

test("aiming changes the chosen lane, cancels without movement and can cross the long gap", () => {
    const run = game.newRun(tracks[0]);
    assert.equal(game.move(run, "jump"), "aim");
    const previousLane = run.aimLane;
    assert.equal(game.move(run, "left"), "aim");
    assert.ok(run.aimLane < previousLane);
    assert.equal(game.move(run, "forward"), "cancel");
    assert.equal(run.row, 0);
    assert.equal(run.moves, 0);

    const longJump = game.newRun(tracks[2]);
    longJump.row = 652;
    longJump.lane = 0;
    assert.equal(game.move(longJump, "jump"), "aim");
    const destination = longJump.landings[longJump.aimLane];
    assert.ok(destination >= 724);
    game.move(longJump, "jump");
    assert.equal(longJump.row, destination);
    assert.ok(tracks[2].road[destination] & (1 << longJump.lane));
});

for (const [index, track] of tracks.entries()) {
    test(`track ${index + 1} can be finished from the start and every checkpoint`, () => {
        const predecessors = Array.from({ length: track.road.length * lanes }, () => []);
        const reachable = new Set();
        const queue = [];

        function at(row, lane) {
            return Object.assign(game.newRun(track), { row, lane, nextCheckpoint: track.checkpoints.length });
        }

        for (let row = 0; row <= track.finish; row++) {
            for (let lane = 0; lane < lanes; lane++) {
                if (!(track.road[row] & (1 << lane))) continue;
                const start = row * lanes + lane;
                if (row === track.finish) {
                    reachable.add(start);
                    queue.push(start);
                    continue;
                }
                for (const action of ["left", "right", "forward"]) {
                    const run = at(row, lane);
                    const event = game.move(run, action);
                    if (event === "move" || event === "finish") {
                        predecessors[run.row * lanes + run.lane].push(start);
                    }
                }
                const aiming = at(row, lane);
                if (game.move(aiming, "jump") !== "aim") continue;
                let previousLane;
                do {
                    previousLane = aiming.aimLane;
                    game.move(aiming, "left");
                } while (aiming.aimLane !== previousLane);
                do {
                    const run = { ...aiming };
                    game.move(run, "jump");
                    predecessors[run.row * lanes + run.lane].push(start);
                    previousLane = aiming.aimLane;
                    game.move(aiming, "right");
                } while (aiming.aimLane !== previousLane);
            }
        }
        for (let index = 0; index < queue.length; index++) {
            for (const source of predecessors[queue[index]]) {
                if (!reachable.has(source)) {
                    reachable.add(source);
                    queue.push(source);
                }
            }
        }
        for (const [row, lane] of [[0, 8], ...track.checkpoints]) {
            assert.ok(reachable.has(row * lanes + lane), `No route from row ${row}, lane ${lane}`);
        }
    });
}
