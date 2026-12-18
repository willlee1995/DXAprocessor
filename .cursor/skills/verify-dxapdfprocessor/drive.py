#!/usr/bin/env python3
"""Drive the DXA VFA Attach window on X11.

One process per run. The run's pid and window id are recorded in
proof/active-run.json. Cleanup kills that pid. It does not delete proof/.
"""

from __future__ import annotations

import json
import os
import shutil
import signal
import subprocess
import sys
import time
from pathlib import Path

SKILL_DIR = Path(__file__).resolve().parent
REPO = SKILL_DIR.parents[2]
NATIVE = REPO / "native"
BINARY = NATIVE / "target" / "debug" / "dxapdfprocessor"
PROOF = SKILL_DIR / "proof"
ACTIVE = PROOF / "active-run.json"
LAVAPIPE = Path("/usr/share/vulkan/icd.d/lvp_icd.json")
TMUX_CONF = Path("/exec-daemon/tmux.portal.conf")


def main() -> int:
    if len(sys.argv) < 2 or sys.argv[1] in {"-h", "--help"}:
        print(
            "usage: drive.py launch | doctor | drive save-connection | cleanup",
            file=sys.stderr,
        )
        return 2
    command = sys.argv[1]
    if command == "launch":
        return launch()
    if command == "doctor":
        return doctor()
    if command == "drive":
        if len(sys.argv) != 3 or sys.argv[2] != "save-connection":
            print("only mapped drive is: drive.py drive save-connection", file=sys.stderr)
            return 2
        return drive_save()
    if command == "cleanup":
        return cleanup()
    print(f"unknown command {command}", file=sys.stderr)
    return 2


def launch() -> int:
    if ACTIVE.exists():
        previous = json.loads(ACTIVE.read_text())
        if pid_alive(previous.get("pid")):
            print(
                f"refusing to start a second window; pid {previous['pid']} is still running",
                file=sys.stderr,
            )
            return 1
    PROOF.mkdir(parents=True, exist_ok=True)
    run_id = time.strftime("%Y%m%d-%H%M%S")
    run_dir = Path(f"/tmp/dxa-verify-{run_id}")
    run_dir.mkdir(parents=True)
    config_path = run_dir / "config.toml"
    runtime = run_dir / "runtime"
    runtime.mkdir()
    os.chmod(runtime, 0o700)
    build = subprocess.run(
        ["cargo", "build", "-p", "dxapdfprocessor"],
        cwd=NATIVE,
        check=False,
    )
    if build.returncode != 0:
        print("cargo build failed", file=sys.stderr)
        return build.returncode
    if not BINARY.exists():
        print(f"binary missing: {BINARY}", file=sys.stderr)
        return 1
    env = os.environ.copy()
    env["DXA_CONFIG"] = str(config_path)
    env["XDG_RUNTIME_DIR"] = str(runtime)
    env.setdefault("DISPLAY", ":1")
    if LAVAPIPE.exists() and not Path("/dev/dri").exists():
        env["VK_DRIVER_FILES"] = str(LAVAPIPE)
        env["VK_ICD_FILENAMES"] = str(LAVAPIPE)
    session = f"dxa-verify-{run_id}"
    log_path = run_dir / "app.log"
    tmux = tmux_base()
    subprocess.run(
        tmux + ["new-session", "-d", "-s", session, "-c", str(REPO)],
        check=True,
    )
    inner = (
        f"export DXA_CONFIG={sh_quote(str(config_path))} "
        f"XDG_RUNTIME_DIR={sh_quote(str(runtime))} "
        f"DISPLAY={sh_quote(env['DISPLAY'])} "
        + (
            f"VK_DRIVER_FILES={sh_quote(env['VK_DRIVER_FILES'])} "
            f"VK_ICD_FILENAMES={sh_quote(env['VK_ICD_FILENAMES'])} "
            if "VK_DRIVER_FILES" in env
            else ""
        )
        + f"; exec {sh_quote(str(BINARY))} > {sh_quote(str(log_path))} 2>&1"
    )
    subprocess.run(tmux + ["send-keys", "-t", session, inner, "C-m"], check=True)
    deadline = time.time() + 20
    pid = None
    wid = None
    while time.time() < deadline:
        pid = session_pid(tmux, session)
        if pid:
            wid = window_for_pid(pid)
        if wid and grab_has_text(wid, env["DISPLAY"], run_dir / "ready.png", "8042"):
            break
        time.sleep(0.4)
    if not pid or not wid:
        print(f"window did not appear; log {log_path}", file=sys.stderr)
        if log_path.exists():
            print(log_path.read_text()[-2000:], file=sys.stderr)
        kill_run(pid, tmux, session)
        return 1
    state = {
        "run_id": run_id,
        "pid": pid,
        "wid": wid,
        "session": session,
        "display": env["DISPLAY"],
        "config": str(config_path),
        "binary": str(BINARY.resolve()),
        "run_dir": str(run_dir),
    }
    ACTIVE.write_text(json.dumps(state, indent=2) + "\n")
    print(f"ready pid={pid} wid={wid} config={config_path}")
    return 0


def doctor() -> int:
    state = load_state()
    if state is None:
        return 1
    pid = state["pid"]
    if not pid_alive(pid):
        print(f"pid {pid} is not running", file=sys.stderr)
        return 1
    exe = Path(f"/proc/{pid}/exe").resolve()
    if exe != Path(state["binary"]).resolve():
        print(f"pid {pid} is {exe}, expected {state['binary']}", file=sys.stderr)
        return 1
    environ = Path(f"/proc/{pid}/environ").read_bytes().split(b"\0")
    expected = f"DXA_CONFIG={state['config']}".encode()
    if expected not in environ:
        print(f"pid {pid} is not using {state['config']}", file=sys.stderr)
        return 1
    name = subprocess.run(
        ["xdotool", "getwindowname", state["wid"]],
        check=False,
        capture_output=True,
        text=True,
    )
    if name.returncode != 0 or name.stdout.strip() != "DXA VFA Attach":
        print(f"window {state['wid']} is not DXA VFA Attach", file=sys.stderr)
        return 1
    print(f"ok pid={pid} wid={state['wid']} config={state['config']}")
    return 0


def drive_save() -> int:
    if doctor() != 0:
        return 1
    state = load_state()
    assert state is not None
    proof = PROOF / "save-connection"
    if proof.exists():
        shutil.rmtree(proof)
    proof.mkdir(parents=True)
    display = state["display"]
    wid = state["wid"]
    before = proof / "before.png"
    if not grab(wid, display, before):
        print("screenshot failed", file=sys.stderr)
        return 1
    url_box = find_http(before)
    if url_box is None:
        print("Base URL text was not on screen", file=sys.stderr)
        return 1
    # cmd-a is Super on this X11 build, and Super opens the desktop menu.
    # Drag across the URL text instead. Typing then replaces the selection.
    drag_select(wid, display, url_box)
    time.sleep(0.2)
    subprocess.run(
        ["xdotool", "type", "--delay", "15", "http://127.0.0.1:9999"],
        check=True,
    )
    time.sleep(0.3)
    typed = proof / "typed.png"
    grab(wid, display, typed)
    save_box = rightmost_blue(typed, upper=True)
    if save_box is None:
        print("Save connection button was not on screen", file=sys.stderr)
        return 1
    click(wid, display, center(save_box))
    config = Path(state["config"])
    deadline = time.time() + 5
    text = ""
    while time.time() < deadline:
        if config.exists():
            text = config.read_text()
            if "http://127.0.0.1:9999" in text:
                break
        time.sleep(0.2)
    after = proof / "after.png"
    grab(wid, display, after)
    shutil.copy(config, proof / "config.toml") if config.exists() else None
    result = proof / "result.txt"
    ok = "base_url = " in text and 'http://127.0.0.1:9999' in text and "http://127.0.0.1:8042" not in text
    result.write_text(
        f"feature=save-connection\nentry=Save connection button\nok={ok}\nconfig={config}\n\n{text}\n"
    )
    if not ok:
        print(f"saved config did not contain only the typed URL\n{text}", file=sys.stderr)
        return 1
    print(f"saved {config}")
    print(f"proof {proof}")
    return 0


def cleanup() -> int:
    if not ACTIVE.exists():
        print("no active run")
        return 0
    state = json.loads(ACTIVE.read_text())
    kill_run(state.get("pid"), tmux_base(), state.get("session"))
    run_dir = state.get("run_dir")
    if run_dir:
        shutil.rmtree(run_dir, ignore_errors=True)
    ACTIVE.unlink(missing_ok=True)
    print("stopped")
    return 0


def load_state() -> dict | None:
    if not ACTIVE.exists():
        print(f"no active run at {ACTIVE}; launch first", file=sys.stderr)
        return None
    return json.loads(ACTIVE.read_text())


def tmux_base() -> list[str]:
    if TMUX_CONF.exists():
        return ["tmux", "-f", str(TMUX_CONF)]
    return ["tmux"]


def session_pid(tmux: list[str], session: str) -> int | None:
    listed = subprocess.run(
        tmux + ["list-panes", "-t", session, "-F", "#{pane_pid}"],
        check=False,
        capture_output=True,
        text=True,
    )
    if listed.returncode != 0:
        return None
    pane = listed.stdout.strip().splitlines()
    if not pane:
        return None
    parent = int(pane[0])
    children = subprocess.run(
        ["ps", "-o", "pid=", "--ppid", str(parent)],
        check=False,
        capture_output=True,
        text=True,
    )
    kids = [int(line) for line in children.stdout.split() if line.strip().isdigit()]
    return kids[0] if kids else parent


def window_for_pid(pid: int) -> str | None:
    found = subprocess.run(
        ["xdotool", "search", "--pid", str(pid)],
        check=False,
        capture_output=True,
        text=True,
    )
    if found.returncode != 0:
        return None
    for wid in found.stdout.split():
        name = subprocess.run(
            ["xdotool", "getwindowname", wid],
            check=False,
            capture_output=True,
            text=True,
        )
        if name.stdout.strip() == "DXA VFA Attach":
            return wid
    return None


def grab_has_text(wid: str, display: str, path: Path, needle: str) -> bool:
    if not grab(wid, display, path):
        return False
    return find_phrase(path, needle) is not None


def grab(wid: str, display: str, path: Path) -> bool:
    info = subprocess.run(
        ["xwininfo", "-id", wid],
        check=False,
        capture_output=True,
        text=True,
    )
    if info.returncode != 0:
        return False
    fields = {}
    for line in info.stdout.splitlines():
        line = line.strip()
        for label, key in (
            ("Absolute upper-left X:", "x"),
            ("Absolute upper-left Y:", "y"),
            ("Width:", "w"),
            ("Height:", "h"),
        ):
            if line.startswith(label):
                fields[key] = line.split()[-1]
    if len(fields) != 4:
        return False
    path.parent.mkdir(parents=True, exist_ok=True)
    shot = subprocess.run(
        [
            "ffmpeg",
            "-y",
            "-f",
            "x11grab",
            "-video_size",
            f"{fields['w']}x{fields['h']}",
            "-i",
            f"{display}+{fields['x']},{fields['y']}",
            "-frames:v",
            "1",
            "-update",
            "1",
            str(path),
        ],
        check=False,
        capture_output=True,
    )
    return shot.returncode == 0 and path.exists() and path.stat().st_size > 0


def find_http(image: Path) -> tuple[int, int, int, int] | None:
    proc = subprocess.run(
        ["tesseract", str(image), "stdout", "tsv"],
        check=False,
        capture_output=True,
        text=True,
    )
    if proc.returncode != 0:
        return None
    for line in proc.stdout.splitlines()[1:]:
        parts = line.split("\t")
        if len(parts) < 12:
            continue
        if parts[11].lower().startswith("http"):
            try:
                return tuple(int(parts[i]) for i in (6, 7, 8, 9))  # type: ignore[return-value]
            except ValueError:
                return None
    return None


def rightmost_blue(image: Path, upper: bool) -> tuple[int, int, int, int] | None:
    from PIL import Image

    im = Image.open(image).convert("RGB")
    width, height = im.size
    pixels = im.load()
    seen = bytearray(width * height)
    boxes: list[tuple[int, int, int, int]] = []
    for y in range(height):
        for x in range(width):
            index = y * width + x
            if seen[index] or not is_accent(pixels[x, y]):
                continue
            stack = [(x, y)]
            seen[index] = 1
            min_x = max_x = x
            min_y = max_y = y
            count = 0
            while stack:
                cx, cy = stack.pop()
                count += 1
                min_x = min(min_x, cx)
                max_x = max(max_x, cx)
                min_y = min(min_y, cy)
                max_y = max(max_y, cy)
                for nx, ny in ((cx - 1, cy), (cx + 1, cy), (cx, cy - 1), (cx, cy + 1)):
                    if nx < 0 or ny < 0 or nx >= width or ny >= height:
                        continue
                    nindex = ny * width + nx
                    if seen[nindex] or not is_accent(pixels[nx, ny]):
                        continue
                    seen[nindex] = 1
                    stack.append((nx, ny))
            if count < 200:
                continue
            boxes.append((min_x, min_y, max_x - min_x + 1, max_y - min_y + 1))
    band = [box for box in boxes if (box[1] + box[3] / 2) < height * 0.55] if upper else boxes
    if not band:
        return None
    return max(band, key=lambda box: box[0] + box[2])


def is_accent(pixel: tuple[int, int, int]) -> bool:
    red, green, blue = pixel
    return 20 <= red <= 90 and 70 <= green <= 160 and blue >= 200 and blue > red + 80


def find_phrase(image: Path, phrase: str) -> tuple[int, int, int, int] | None:
    proc = subprocess.run(
        ["tesseract", str(image), "stdout", "tsv"],
        check=False,
        capture_output=True,
        text=True,
    )
    if proc.returncode != 0:
        return None
    rows = []
    for line in proc.stdout.splitlines()[1:]:
        parts = line.split("\t")
        if len(parts) < 12:
            continue
        text = parts[11].strip()
        if not text:
            continue
        try:
            left, top, width, height = (int(parts[i]) for i in (6, 7, 8, 9))
        except ValueError:
            continue
        rows.append((parts[2], parts[3], parts[4], left, top, width, height, text))
    wanted = phrase.lower().split()
    lines: dict[tuple[str, str, str], list] = {}
    for row in rows:
        lines.setdefault(row[:3], []).append(row)
    for words in lines.values():
        words.sort(key=lambda item: item[3])
        texts = [item[7].lower() for item in words]
        for start in range(len(texts)):
            if texts[start : start + len(wanted)] == wanted:
                chosen = words[start : start + len(wanted)]
                left = min(item[3] for item in chosen)
                top = min(item[4] for item in chosen)
                right = max(item[3] + item[5] for item in chosen)
                bottom = max(item[4] + item[6] for item in chosen)
                return (left, top, right - left, bottom - top)
            blob = texts[start].replace(" ", "")
            if len(wanted) == 1 and wanted[0] in blob:
                return words[start][3:7]
    return None


def center(box: tuple[int, int, int, int]) -> tuple[int, int]:
    left, top, width, height = box
    return (left + width // 2, top + height // 2)


def window_origin(wid: str) -> tuple[int, int]:
    info = subprocess.run(
        ["xwininfo", "-id", wid],
        check=True,
        capture_output=True,
        text=True,
    )
    origin_x = origin_y = 0
    for line in info.stdout.splitlines():
        line = line.strip()
        if line.startswith("Absolute upper-left X:"):
            origin_x = int(line.split()[-1])
        elif line.startswith("Absolute upper-left Y:"):
            origin_y = int(line.split()[-1])
    return origin_x, origin_y


def click(wid: str, display: str, point: tuple[int, int]) -> None:
    del display
    origin_x, origin_y = window_origin(wid)
    x, y = point
    subprocess.run(["xdotool", "windowactivate", "--sync", wid], check=False)
    subprocess.run(
        ["xdotool", "mousemove", str(origin_x + x), str(origin_y + y), "click", "1"],
        check=True,
    )


def drag_select(wid: str, display: str, box: tuple[int, int, int, int]) -> None:
    del display
    origin_x, origin_y = window_origin(wid)
    left, top, width, height = box
    y = origin_y + top + height // 2
    start = origin_x + left + 2
    end = origin_x + left + max(width - 2, 2)
    subprocess.run(["xdotool", "windowactivate", "--sync", wid], check=False)
    subprocess.run(["xdotool", "mousemove", str(start), str(y), "mousedown", "1"], check=True)
    subprocess.run(["xdotool", "mousemove", str(end), str(y), "mouseup", "1"], check=True)


def kill_run(pid: int | None, tmux: list[str], session: str | None) -> None:
    if pid and pid_alive(pid):
        os.kill(pid, signal.SIGTERM)
        for _ in range(20):
            if not pid_alive(pid):
                break
            time.sleep(0.1)
        if pid_alive(pid):
            os.kill(pid, signal.SIGKILL)
    if session:
        subprocess.run(tmux + ["kill-session", "-t", session], check=False, capture_output=True)


def pid_alive(pid: int | None) -> bool:
    if not pid:
        return False
    try:
        os.kill(pid, 0)
    except OSError:
        return False
    return True


def sh_quote(value: str) -> str:
    return "'" + value.replace("'", "'\\''") + "'"


if __name__ == "__main__":
    sys.exit(main())
