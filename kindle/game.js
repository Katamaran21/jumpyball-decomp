var JumpyBall = (function () {
    var LANES = 16;
    var ROLL_RANGE = 8;
    var JUMP_RANGE = 36;
    var LOOK_AHEAD = 88;

    function decodeTrack(data) {
        var road = [];
        var markers = [];
        var checkpoints = data[1];
        var offset, index, point;
        for (offset = 0; offset < data[0].length; offset += 4) {
            road.push(parseInt(data[0].substr(offset, 4), 16));
        }
        for (index = 0; index < checkpoints.length; index++) {
            point = checkpoints[index];
            markers[point[0]] = markers[point[0]] | (1 << point[1]);
        }
        return { road: road, markers: markers, checkpoints: checkpoints, finish: road.length - 1 };
    }

    function onRoad(track, row, lane) {
        return lane >= 0 && lane < LANES && (track.road[row] & (1 << lane)) !== 0;
    }

    function rollTo(track, row, lane) {
        var limit = Math.min(row + ROLL_RANGE, track.finish);
        while (row < limit && onRoad(track, row + 1, lane)) {
            row++;
        }
        return row;
    }

    function landingRows(track, row, lane) {
        var limit = Math.min(row + JUMP_RANGE, track.finish);
        var visibleEnd = Math.min(row + LOOK_AHEAD, track.finish);
        var platform = row + 1;
        var preferred = Math.min(row + 12, track.finish);
        var rows = [];
        var target, start, candidate;
        while (platform <= visibleEnd && !track.road[platform]) {
            platform++;
        }
        if (platform > limit) {
            limit = Math.min(platform + 4, visibleEnd);
        }
        for (target = 0; target < LANES; target++) {
            start = row + Math.max(1, 4 * (Math.abs(target - lane) - 1));
            candidate = Math.max(start, preferred);
            while (candidate <= limit && !onRoad(track, candidate, target)) {
                candidate++;
            }
            if (candidate > limit) {
                candidate = Math.min(preferred - 1, limit);
                while (candidate >= start && !onRoad(track, candidate, target)) {
                    candidate--;
                }
            }
            rows[target] = candidate >= start ? candidate : -1;
        }
        return rows;
    }

    function newRun(track) {
        return {
            track: track, row: 0, lane: 8, spawnRow: 0, spawnLane: 8,
            nextCheckpoint: 0, moves: 0, landings: null, aimLane: -1
        };
    }

    function arrive(run, row, lane) {
        var points = run.track.checkpoints;
        var saved = false;
        run.row = row;
        run.lane = lane;
        run.moves++;
        while (run.nextCheckpoint < points.length && points[run.nextCheckpoint][0] <= row) {
            run.spawnRow = points[run.nextCheckpoint][0];
            run.spawnLane = points[run.nextCheckpoint][1];
            run.nextCheckpoint++;
            saved = true;
        }
        if (row === run.track.finish) {
            return "finish";
        }
        return saved ? "checkpoint" : "move";
    }

    function move(run, action) {
        var step = action === "left" ? -1 : 1;
        var row, lane, best, landings;
        if (run.row === run.track.finish) {
            return "finish";
        }
        if (run.landings) {
            if (action === "forward") {
                run.landings = null;
                return "cancel";
            }
            if (action === "jump") {
                row = run.landings[run.aimLane];
                run.landings = null;
                return arrive(run, row, run.aimLane);
            }
            lane = run.aimLane + step;
            while (lane >= 0 && lane < LANES && run.landings[lane] < 0) {
                lane += step;
            }
            if (lane >= 0 && lane < LANES) {
                run.aimLane = lane;
            }
            return "aim";
        }
        if (action === "jump") {
            landings = landingRows(run.track, run.row, run.lane);
            best = -1;
            for (lane = 0; lane < LANES; lane++) {
                if (landings[lane] >= 0 && (best < 0 ||
                        Math.abs(lane - run.lane) < Math.abs(best - run.lane))) {
                    best = lane;
                }
            }
            if (best < 0) {
                return "noLanding";
            }
            run.landings = landings;
            run.aimLane = best;
            return "aim";
        }
        if (action === "forward") {
            row = rollTo(run.track, run.row, run.lane);
            if (row === run.row) {
                run.row = run.spawnRow;
                run.lane = run.spawnLane;
                run.moves++;
                return "fall";
            }
            return arrive(run, row, run.lane);
        }
        lane = run.lane + step;
        return onRoad(run.track, run.row, lane) ? arrive(run, run.row, lane) : "edge";
    }

    function drawTrack(view, surface, ball, run) {
        var width = view.clientWidth;
        var height = view.clientHeight;
        var html = [];
        var last = Math.min(run.track.finish, run.row + LOOK_AHEAD);
        var row, depth, mask, lane, bit, top, bottom, left, right, style, fraction;

        function scale(distance) {
            return 18 / (18 + distance);
        }

        function projectX(column, distance) {
            return Math.round(width / 2 + (column - LANES / 2) * (width - 16) / LANES * scale(distance));
        }

        function projectY(distance) {
            return Math.round(27 + (height - 37) * scale(distance));
        }

        function rect(kind, xPos, yPos, rectWidth, rectHeight) {
            return '<div class="' + kind + '" style="left:' + xPos + 'px;top:' + yPos +
                'px;width:' + rectWidth + 'px;height:' + rectHeight + 'px"></div>';
        }

        for (row = last; row >= run.row; row--) {
            depth = row - run.row;
            mask = run.track.road[row];
            top = projectY(depth + 1);
            bottom = projectY(depth);
            if (!mask || top === bottom) {
                continue;
            }
            for (lane = 0; lane < LANES; lane++) {
                bit = 1 << lane;
                if (!(mask & bit)) {
                    continue;
                }
                style = (lane + row) % 2 ? "stone" : "light";
                if (run.track.markers[row] & bit) {
                    style = "checkpoint";
                } else if (row === run.track.finish && lane % 2) {
                    style = "finish";
                }
                left = projectX(lane, depth + 0.5);
                right = projectX(lane + 1, depth + 0.5);
                html.push(rect("tile " + style, left, top, Math.max(1, right - left - 1), bottom - top));
            }
        }
        if (run.landings) {
            depth = run.landings[run.aimLane] - run.row;
            for (fraction = 0.12; fraction < 0.88; fraction += 0.12) {
                left = projectX(run.lane + (run.aimLane - run.lane) * fraction + 0.5, depth * fraction);
                top = projectY(depth * fraction + 0.5);
                html.push(rect("dot", left - 1, top - 1, 3, 3));
            }
            left = projectX(run.aimLane + 0.5, depth + 0.5);
            top = projectY(depth + 0.5);
            html.push(rect("target", left - 5, top - 5, 7, 7));
        }
        surface.innerHTML = html.join("");
        ball.style.left = projectX(run.lane + 0.5, 0.45) - 14 + "px";
        ball.style.top = projectY(0.45) - 27 + "px";
        ball.style.visibility = "visible";
    }

    function mount(data) {
        var tracks = [];
        var names = ["Лёд", "Пустыня", "Трава"];
        var index, run, active;
        var info = document.getElementById("info");
        var status = document.getElementById("status");
        var view = document.getElementById("view");
        var surface = document.getElementById("track");
        var ball = document.getElementById("ball");
        var forward = document.getElementById("forward");
        var jump = document.getElementById("jump");
        var messages = {
            start: "Катите мяч вперёд. Перед разрывом выберите «Прыжок».",
            edge: "Сбоку обрыв. Выберите другую полосу или прыгните.",
            cancel: "Прыжок отменён.",
            noLanding: "Нет площадки для прыжка. Попробуйте другую полосу.",
            checkpoint: "Чекпоинт сохранён.",
            finish: "Финиш! Выберите другую трассу или начните заново."
        };

        function render(event) {
            info.innerHTML = names[active] + " &nbsp; | &nbsp; " +
                Math.floor(100 * run.row / run.track.finish) + "% &nbsp; | &nbsp; Ходы: " + run.moves;
            forward.innerHTML = run.landings ? "Отмена" : "Вперёд";
            jump.innerHTML = run.landings ? "Подтвердить" : "Прыжок";
            if (event === "aim") {
                status.innerHTML = "Посадка: полоса " + (run.aimLane + 1) + " из " + LANES +
                    ". Влево/вправо — выбрать, «Подтвердить» — прыгнуть.";
            } else if (event === "fall") {
                status.innerHTML = run.spawnRow ? "Падение. Возврат к чекпоинту." : "Падение. Возврат на старт.";
            } else if (event === "move") {
                status.innerHTML = onRoad(run.track, run.row + 1, run.lane) ? "" :
                    "Впереди разрыв. Смените полосу или прыгните.";
            } else {
                status.innerHTML = messages[event];
            }
            drawTrack(view, surface, ball, run);
        }

        function start(level) {
            active = level;
            run = newRun(tracks[level]);
            render("start");
        }

        function bindAction(action) {
            document.getElementById(action).onclick = function () {
                render(move(run, action));
                return false;
            };
        }

        function bindLevel(level) {
            document.getElementById("level" + (level + 1)).onclick = function () {
                start(level);
                return false;
            };
        }

        for (index = 0; index < data.length; index++) {
            tracks.push(decodeTrack(data[index]));
            bindLevel(index);
        }
        bindAction("forward");
        bindAction("jump");
        bindAction("left");
        bindAction("right");
        document.getElementById("restart").onclick = function () {
            start(active);
            return false;
        };
        window.onresize = function () {
            drawTrack(view, surface, ball, run);
        };
        start(0);
    }

    return { mount: mount, decodeTrack: decodeTrack, newRun: newRun, move: move };
}());
