"""Host-wide FIFO for agents that operate the desktop themselves."""
import argparse
import errno
import json
import os
from pathlib import Path
import sqlite3
import subprocess
import sys
import time
from contextlib import contextmanager


LAB = (Path(os.environ["LOCALAPPDATA"]) if os.name == "nt" else
       Path.home() / "Library/Application Support") / "AgentGibbonTestLab"
WAIT, RUN, LEASE = 3600, 600, 60
ACTIVE = ("running", "cleanup", "confirmed")


@contextmanager
def transaction(db):
    db.execute("BEGIN IMMEDIATE")
    with db:
        yield


def connect():
    LAB.mkdir(mode=0o700, parents=True, exist_ok=True)
    db = sqlite3.connect(LAB / "queue.sqlite3", isolation_level=None)
    db.row_factory = sqlite3.Row
    db.execute("""CREATE TABLE IF NOT EXISTS jobs (
        id INTEGER PRIMARY KEY AUTOINCREMENT, root TEXT, phase TEXT, pid INTEGER,
        created REAL, pulse REAL, agent REAL, started REAL, deadline REAL, duration REAL,
        reason TEXT DEFAULT '', evidence TEXT DEFAULT '')""")
    with transaction(db):
        columns = {row["name"] for row in db.execute("PRAGMA table_info(jobs)")}
        if "name" not in columns:
            db.execute("ALTER TABLE jobs ADD COLUMN name TEXT DEFAULT ''")
    return db


def lock(name):
    handle = (LAB / name).open("a+b")
    try:
        if os.name == "nt":
            import msvcrt
            handle.seek(0)
            msvcrt.locking(handle.fileno(), msvcrt.LK_NBLCK, 1)
        else:
            import fcntl
            fcntl.flock(handle, fcntl.LOCK_EX | fcntl.LOCK_NB)
    except OSError as exc:
        handle.close()
        if exc.errno in (errno.EACCES, errno.EAGAIN, errno.EDEADLK):
            return None
        raise
    return handle


def output(value):
    print(json.dumps(value, ensure_ascii=False), flush=True)


def rows(db):
    return [dict(r) for r in db.execute(
        "SELECT * FROM jobs WHERE phase IN ('waiting','running','cleanup','confirmed') ORDER BY id")]


def stale(stamp):
    return not 0 <= time.time() - stamp < LEASE


def snapshot(db):
    now = time.time()
    db.execute("""UPDATE jobs SET phase='expired',reason='waiting holder lost'
        WHERE phase='waiting' AND (pulse<? OR pulse>?)""", (now-LEASE, now))
    jobs = rows(db)
    for job in jobs:
        job["holder_live"] = not stale(job["pulse"])
        job["agent_live"] = not stale(job["agent"])
        if not job["holder_live"] and job["phase"] in ACTIVE:
            job["blocked"] = "holder heartbeat lost; cleanup verification required"
    avg = db.execute("""SELECT avg(duration) FROM
        (SELECT duration FROM jobs WHERE phase='done' ORDER BY id DESC LIMIT 20)""").fetchone()[0]
    return {"jobs": jobs, "historical_mean_seconds": avg}


def monitor(db):
    handle = lock("queue-window.lock")
    if not handle:
        return
    import tkinter as tk
    root = tk.Tk()
    root.title("GUI 시험 대기열")
    root.attributes("-topmost", True)
    root.configure(bg="#202329", padx=20, pady=14)
    root.columnconfigure(0, minsize=275)

    def label(row, column, size=14, color="#edf1f6"):
        widget = tk.Label(root, font=("Helvetica", size, "bold" if size >= 17 else "normal"),
                          fg=color, bg="#202329", anchor="w", justify="left",
                          wraplength=270 if column == 0 else 165, pady=5, takefocus=False)
        widget.grid(row=row, column=column, sticky="w" if column == 0 else "e")
        return widget

    summary = label(0, 0, 15, "#80dcb3")
    state = label(0, 1, 12, "#adb8c7")
    title = label(1, 0, 20)
    elapsed = label(1, 1)
    started = label(2, 0, 14, "#adb8c7")
    duration = label(2, 1, 14, "#adb8c7")
    bar = tk.Canvas(root, width=400, height=5, bg="#424853", highlightthickness=0)
    bar.grid(row=3, column=0, columnspan=2, pady=9, sticky="ew")
    label(4, 0, 13, "#adb8c7").config(text="대기 순서")
    label(4, 1, 13, "#adb8c7").config(text="예상 시작")
    entries = [(label(i, 0, 15), label(i, 1)) for i in range(5, 8)]
    extra = label(8, 0, 13, "#adb8c7")
    finish = label(9, 0, 16, "#8cbfff")
    remaining = label(9, 1, 15, "#8cbfff")

    def clock(stamp):
        return time.strftime("%H:%M:%S", time.localtime(stamp))

    def interval(seconds):
        minutes, seconds = divmod(max(0, round(seconds)), 60)
        return f"{minutes}분 {seconds:02}초"

    def name(job):
        return job["name"] or f"시험 #{job['id']}"

    def refresh():
        data = snapshot(db)
        jobs = data["jobs"]
        if not jobs:
            root.destroy()
            return
        waiting = [j for j in jobs if j["phase"] == "waiting"]
        active = next((j for j in jobs if j["phase"] in ACTIVE), None)
        avg = data["historical_mean_seconds"]
        now = time.time()
        spent = max(0, now - active["started"]) if active else 0
        running = bool(active and active["phase"] == "running" and active["holder_live"]
                       and active["agent_live"])
        summary.config(text=f"진행 중  {int(running)}건     대기  {len(waiting)}건")
        title.config(text=name(active) if active else "실행 잠금 대기")
        started.config(text="시작  " + clock(active["started"]) if active else "시작 전")
        elapsed.config(text=interval(spent) + " 경과" if active else "")
        duration.config(text="예상 " + interval(avg) if avg else "이력 없음")
        bar.delete("all")
        if avg and active:
            bar.create_rectangle(0, 0, bar.winfo_width() * min(1, spent / avg), 5,
                                 fill="#80dcb3", outline="")
        if not active:
            status = "대기 중"
        elif not running:
            status = "정리 확인 대기"
        elif not avg:
            status = "이력 없음"
        elif spent >= avg:
            status = "예상 시간 초과"
        else:
            status = "최근 완료 이력 기준"
        state.config(text=status)
        next_start = active["started"] + avg if running and avg and spent < avg else None
        for index, (task, estimate) in enumerate(entries):
            if index >= len(waiting):
                task.grid_remove()
                estimate.grid_remove()
                continue
            task.grid()
            estimate.grid()
            task.config(text=f"{index + 1}    {name(waiting[index])}")
            estimate.config(text=clock(next_start + index * avg) if next_start else "—")
        extra.config(text=f"외 {len(waiting)-3}건" if len(waiting) > 3 else "")
        end = next_start + len(waiting) * avg if next_start else None
        finish.config(text="전체 종료 예상  " + (clock(end) if end else "—"))
        remaining.config(text=interval(end - now) + " 남음" if end else status)
        root.after(750, refresh)

    refresh()
    root.mainloop()


def reserve(db, name):
    begin = time.monotonic()
    now = time.time()
    jid = db.execute("""INSERT INTO jobs(root,phase,pid,created,pulse,agent,name)
        VALUES (?,'waiting',?,?,?,?,?)""", (str(Path.cwd().resolve()), os.getpid(), now, now, now, name.strip()[:80])).lastrowid
    output({"id": jid, "phase": "waiting"})
    subprocess.Popen([sys.executable, str(Path(__file__).resolve()), "window"],
                     stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=sys.stderr,
                     start_new_session=os.name != "nt")
    handle = None
    while True:
        with transaction(db):
            now = time.time()
            db.execute("""UPDATE jobs SET phase='expired',reason='waiting holder lost'
                WHERE phase='waiting' AND id!=? AND (pulse<? OR pulse>?)""", (jid, now-LEASE, now))
            job = db.execute("SELECT * FROM jobs WHERE id=?", (jid,)).fetchone()
            phase = job["phase"]
            if phase == "expired":
                return 2
            db.execute("UPDATE jobs SET pulse=? WHERE id=?", (now, jid))
            if phase == "waiting":
                if time.monotonic() - begin >= WAIT or stale(job["agent"]):
                    db.execute("UPDATE jobs SET phase='expired',reason='wait timeout or agent heartbeat lost' WHERE id=?", (jid,))
                    output({"id": jid, "phase": "BLOCKED", "wait_seconds": time.monotonic()-begin})
                    return 2
                pending = rows(db)
                if pending[0]["id"] == jid and not any(j["phase"] in ACTIVE for j in pending):
                    handle = lock("local.execution.lock")
                    if handle:
                        acquired = time.monotonic()
                        db.execute("UPDATE jobs SET phase='running',started=?,agent=?,deadline=? WHERE id=?",
                                   (now, now, acquired + RUN, jid))
            elif phase == "running":
                reason = ("test timeout" if time.monotonic()-acquired >= RUN else
                          "agent heartbeat lost" if stale(job["agent"]) else "")
                if reason:
                    db.execute("UPDATE jobs SET phase='cleanup',reason=? WHERE id=?", (reason, jid))
            elif phase == "confirmed":
                db.execute("UPDATE jobs SET phase='done',duration=? WHERE id=?",
                           (time.monotonic()-acquired, jid))
                break
        time.sleep(0.25)
    handle.close()
    output({"id": jid, "phase": "done"})
    return 0


def action(db, args):
    with transaction(db):
        job = db.execute("SELECT * FROM jobs WHERE id=?", (args.id,)).fetchone()
        if not job or job["root"] != str(Path.cwd().resolve()):
            raise ValueError("해당 워크트리의 예약 ID를 확인하세요")
        phase = job["phase"]
        if args.command == "heartbeat":
            if phase == "waiting" and not stale(job["agent"]) and not stale(job["pulse"]):
                db.execute("UPDATE jobs SET agent=? WHERE id=?", (time.time(), args.id))
                output({"phase": phase, "gui_allowed": False})
                return 0
            remaining = job["deadline"] - time.monotonic() if job["deadline"] else 0
            if phase != "running" or stale(job["pulse"]) or stale(job["agent"]) or not 0 < remaining <= RUN:
                output({"phase": phase, "gui_allowed": False})
                return 2
            probe = lock("local.execution.lock")
            if probe:
                probe.close()
                output({"phase": phase, "gui_allowed": False, "reason": "holder exited"})
                return 2
            db.execute("UPDATE jobs SET agent=? WHERE id=?", (time.time(), args.id))
            output({"phase": phase, "remaining_seconds": int(remaining), "gui_allowed": True})
        elif args.command == "cleanup" and phase in ("running", "cleanup"):
            db.execute("UPDATE jobs SET phase='cleanup' WHERE id=?", (args.id,))
        elif args.command == "confirm" and phase == "cleanup":
            if not args.evidence.strip():
                raise ValueError("실제 정리 확인 근거가 필요합니다")
            db.execute("UPDATE jobs SET phase='confirmed',evidence=? WHERE id=?", (args.evidence, args.id))
        else:
            raise ValueError(f"현재 상태에서 요청할 수 없습니다 ({phase})")
    return 0


def recover(db, jid):
    # A recovering operator must hold the very same lock throughout inspection.
    handle = lock("local.execution.lock")
    if not handle:
        raise ValueError("기존 프로세스가 잠금을 보유 중입니다")
    with transaction(db):
        job = db.execute("SELECT * FROM jobs WHERE id=?", (jid,)).fetchone()
        if not job or job["phase"] not in ACTIVE or job["root"] != str(Path.cwd().resolve()):
            raise ValueError("복구 대상 예약과 워크트리를 확인하세요")
        db.execute("UPDATE jobs SET phase='cleanup',pid=?,pulse=?,reason='holder recovery' WHERE id=?",
                   (os.getpid(), time.time(), jid))
    # Keep the descriptor open across the operator's cleanup and confirmation.
    while True:
        with transaction(db):
            phase = db.execute("SELECT phase FROM jobs WHERE id=?", (jid,)).fetchone()[0]
            if phase == "confirmed":
                db.execute("UPDATE jobs SET phase='recovered' WHERE id=?", (jid,))
                break
            db.execute("UPDATE jobs SET pulse=? WHERE id=?", (time.time(), jid))
        time.sleep(0.25)
    handle.close()
    output({"id": jid, "phase": "recovered"})


def main():
    cli = argparse.ArgumentParser()
    commands = cli.add_subparsers(dest="command", required=True)
    for name in ("reserve", "status", "window", "heartbeat", "cleanup", "confirm", "recover"):
        parser = commands.add_parser(name)
        if name in ("heartbeat", "cleanup", "confirm", "recover"):
            parser.add_argument("id", type=int)
        if name == "reserve":
            parser.add_argument("--name", default="")
        if name == "confirm":
            parser.add_argument("--evidence", required=True)
    args = cli.parse_args()
    db = connect()
    if args.command == "status":
        result = snapshot(db)
        result["history"] = [dict(row) for row in db.execute(
            "SELECT * FROM jobs WHERE phase IN ('done','expired','recovered') ORDER BY id DESC LIMIT 20")]
        output(result)
    elif args.command == "reserve":
        return reserve(db, args.name)
    elif args.command == "window":
        monitor(db)
    elif args.command == "recover":
        recover(db, args.id)
    else:
        return action(db, args)


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (OSError, ValueError, sqlite3.Error) as error:
        sys.exit(str(error))
