// Formal protocol model of `factory`'s multi-process run lifecycle:
//   - src/cli/run.rs      (find_live / find_resumable / Run::create)
//   - src/cli/stop.rs     (request_stop / driver_alive / mark_stopped)
//   - src/cli/answer.rs   (wake: driver_alive / Phase::WaitingOwner / daemon::spawn)
//   - src/run.rs          (adopt / state.json fencing)
//   - src/scheduler.rs    (mark_stopped / drive / SIGKILL crash recovery)
//
// Two runnable configurations at the bottom of this file:
//   1. `orchestrator_current` — models today's unlocked code; Quint finds exact
//      multi-step counterexamples for the live races in < 1 second.
//   2. `orchestrator_fixed`   — models the locked/fenced protocol; Quint verifies
//      all safety invariants + reachability witnesses (anti-vacuity).

module orchestrator_protocol {
  // Parameterized switches so we can compare today's code vs. the fixed protocol
  // in the exact same model (no duplicated state machine).
  const USE_FEATURE_CREATE_LOCK: bool
  const LOCK_STOP_AND_WAKE: bool
  const STATE_TERMINAL_BEFORE_EVENT: bool

  type Phase = WaitingOwner | Building | Finished
  type Event = RunStarted | RunResumed | StopRequested | RunStopped | RunFinished

  type RunRecord = {
    id: int,
    phase: Phase,
    stopRequested: bool,
    stopped: bool,
    driverPid: int,       // 0 = no driver assigned
    driverAlive: bool,
    events: List[Event],
  }

  // Per-process program counters for concurrent CLI processes
  type RunCliPc = RunIdle | CheckedNoOpen | RunDone
  type StopCliPc = StopIdle | SawDeadDriver | WroteStoppedEvent | StopDone
  type AnswerCliPc = AnswerIdle | SawWaitingNoDriver | AnswerDone

  var runs: int -> RunRecord
  var nextRunId: int
  var nextPid: int
  var runCli1: RunCliPc
  var runCli2: RunCliPc
  var stopCli: StopCliPc
  var stopTarget: int
  var answerCli: AnswerCliPc
  var answerTarget: int

  pure def isTerminalEvent(e: Event): bool =
    e == RunStopped or e == RunFinished

  pure def hasEvent(evts: List[Event], target: Event): bool =
    evts.foldl(false, (acc, e) => acc or e == target)

  pure def noEventAfterTerminal(evts: List[Event]): bool = {
    val res = evts.foldl({ seen: false, ok: true }, (acc, e) =>
      if (acc.seen) { seen: true, ok: false }
      else if (isTerminalEvent(e)) { seen: true, ok: acc.ok }
      else acc
    )
    res.ok
  }

  def openRunIds: Set[int] =
    runs.keys().filter(id => runs.get(id).phase != Finished)

  action init = all {
    runs' = Map(),
    nextRunId' = 1,
    nextPid' = 1,
    runCli1' = RunIdle,
    runCli2' = RunIdle,
    stopCli' = StopIdle,
    stopTarget' = 0,
    answerCli' = AnswerIdle,
    answerTarget' = 0,
  }

  // --- CLI `factory run`: two concurrent invocations racing on the same feature ---

  action runCli1Check = all {
    not(USE_FEATURE_CREATE_LOCK),
    runCli1 == RunIdle,
    openRunIds == Set(),
    runCli1' = CheckedNoOpen,
    runs' = runs,
    nextRunId' = nextRunId,
    nextPid' = nextPid,
    runCli2' = runCli2,
    stopCli' = stopCli,
    stopTarget' = stopTarget,
    answerCli' = answerCli,
    answerTarget' = answerTarget,
  }

  action runCli1Create = {
    val rid = nextRunId
    val newRun: RunRecord = {
      id: rid,
      phase: WaitingOwner,
      stopRequested: false,
      stopped: false,
      driverPid: 0,
      driverAlive: false,
      events: [RunStarted],
    }
    all {
      if (USE_FEATURE_CREATE_LOCK) (runCli1 == RunIdle and openRunIds == Set())
      else (runCli1 == CheckedNoOpen),
      runs' = runs.put(rid, newRun),
      nextRunId' = nextRunId + 1,
      runCli1' = RunDone,
      nextPid' = nextPid,
      runCli2' = runCli2,
      stopCli' = stopCli,
      stopTarget' = stopTarget,
      answerCli' = answerCli,
      answerTarget' = answerTarget,
    }
  }

  action runCli2Check = all {
    not(USE_FEATURE_CREATE_LOCK),
    runCli2 == RunIdle,
    openRunIds == Set(),
    runCli2' = CheckedNoOpen,
    runs' = runs,
    nextRunId' = nextRunId,
    nextPid' = nextPid,
    runCli1' = runCli1,
    stopCli' = stopCli,
    stopTarget' = stopTarget,
    answerCli' = answerCli,
    answerTarget' = answerTarget,
  }

  action runCli2Create = {
    val rid = nextRunId
    val newRun: RunRecord = {
      id: rid,
      phase: WaitingOwner,
      stopRequested: false,
      stopped: false,
      driverPid: 0,
      driverAlive: false,
      events: [RunStarted],
    }
    all {
      if (USE_FEATURE_CREATE_LOCK) (runCli2 == RunIdle and openRunIds == Set())
      else (runCli2 == CheckedNoOpen),
      runs' = runs.put(rid, newRun),
      nextRunId' = nextRunId + 1,
      runCli2' = RunDone,
      nextPid' = nextPid,
      runCli1' = runCli1,
      stopCli' = stopCli,
      stopTarget' = stopTarget,
      answerCli' = answerCli,
      answerTarget' = answerTarget,
    }
  }

  // --- CLI `factory run` resuming a crashed/dead non-terminal run ---

  action resumeDeadRun = {
    nondet rid = runs.keys().oneOf()
    val r = runs.get(rid)
    val pid = nextPid
    all {
      r.phase != Finished,
      not(r.driverAlive),
      not(r.stopRequested),
      runs' = runs.put(rid, {
        ...r,
        phase: Building,
        driverPid: pid,
        driverAlive: true,
        events: r.events.append(RunResumed),
      }),
      nextPid' = nextPid + 1,
      nextRunId' = nextRunId,
      runCli1' = runCli1,
      runCli2' = runCli2,
      stopCli' = stopCli,
      stopTarget' = stopTarget,
      answerCli' = answerCli,
      answerTarget' = answerTarget,
    }
  }

  // --- CLI `factory answer` waking a WaitingOwner run (src/cli/answer.rs:596-633) ---

  action answerCheckUnlocked = {
    nondet rid = runs.keys().oneOf()
    val r = runs.get(rid)
    all {
      not(LOCK_STOP_AND_WAKE),
      answerCli == AnswerIdle,
      r.phase == WaitingOwner,
      not(r.driverAlive),
      answerCli' = SawWaitingNoDriver,
      answerTarget' = rid,
      runs' = runs,
      nextRunId' = nextRunId,
      nextPid' = nextPid,
      runCli1' = runCli1,
      runCli2' = runCli2,
      stopCli' = stopCli,
      stopTarget' = stopTarget,
    }
  }

  action answerWakeSpawn = {
    val candidates = if (LOCK_STOP_AND_WAKE) runs.keys() else Set(answerTarget)
    nondet rid = candidates.oneOf()
    val r = runs.get(rid)
    val pid = nextPid
    all {
      if (LOCK_STOP_AND_WAKE) all {
        answerCli == AnswerIdle,
        r.phase == WaitingOwner,
        not(r.driverAlive),
        not(r.stopRequested),
      } else all {
        answerCli == SawWaitingNoDriver,
        runs.keys().contains(rid),
        // daemon::spawn -> adopt() only checks driver_alive(), NOT phase/stopRequested!
        not(r.driverAlive),
      },
      runs' = runs.put(rid, {
        ...r,
        phase: Building,
        driverPid: pid,
        driverAlive: true,
        events: r.events.append(RunResumed),
      }),
      nextPid' = nextPid + 1,
      answerCli' = AnswerDone,
      answerTarget' = rid,
      nextRunId' = nextRunId,
      runCli1' = runCli1,
      runCli2' = runCli2,
      stopCli' = stopCli,
      stopTarget' = stopTarget,
    }
  }

  // --- CLI `factory stop` (src/cli/stop.rs:18-49 + src/scheduler.rs:2220-2235) ---

  action stopWhileDriverAlive = {
    nondet rid = runs.keys().oneOf()
    val r = runs.get(rid)
    all {
      stopCli == StopIdle,
      r.phase != Finished,
      r.driverAlive,
      runs' = runs.put(rid, {
        ...r,
        stopRequested: true,
        events: r.events.append(StopRequested),
      }),
      stopCli' = StopDone,
      stopTarget' = rid,
      nextRunId' = nextRunId,
      nextPid' = nextPid,
      runCli1' = runCli1,
      runCli2' = runCli2,
      answerCli' = answerCli,
      answerTarget' = answerTarget,
    }
  }

  // Unlocked path (today): stop sets stopRequested, observes !driverAlive, releases lock.
  action stopObserveDeadUnlocked = {
    nondet rid = runs.keys().oneOf()
    val r = runs.get(rid)
    all {
      not(LOCK_STOP_AND_WAKE),
      stopCli == StopIdle,
      r.phase != Finished,
      not(r.driverAlive),
      runs' = runs.put(rid, {
        ...r,
        stopRequested: true,
        events: r.events.append(StopRequested),
      }),
      stopCli' = SawDeadDriver,
      stopTarget' = rid,
      nextRunId' = nextRunId,
      nextPid' = nextPid,
      runCli1' = runCli1,
      runCli2' = runCli2,
      answerCli' = answerCli,
      answerTarget' = answerTarget,
    }
  }

  // Today's mark_stopped writes RunStopped BEFORE state.json set_stopped (two separate steps,
  // allowing SIGKILL or concurrent wake in between).
  action stopWriteEventFirst = {
    val r = runs.get(stopTarget)
    all {
      not(STATE_TERMINAL_BEFORE_EVENT),
      stopCli == SawDeadDriver,
      runs.keys().contains(stopTarget),
      runs' = runs.put(stopTarget, {
        ...r,
        events: if (hasEvent(r.events, RunStopped)) r.events else r.events.append(RunStopped),
      }),
      stopCli' = WroteStoppedEvent,
      stopTarget' = stopTarget,
      nextRunId' = nextRunId,
      nextPid' = nextPid,
      runCli1' = runCli1,
      runCli2' = runCli2,
      answerCli' = answerCli,
      answerTarget' = answerTarget,
    }
  }

  action stopCommitStateAfterEvent = {
    val r = runs.get(stopTarget)
    all {
      not(STATE_TERMINAL_BEFORE_EVENT),
      stopCli == WroteStoppedEvent,
      runs.keys().contains(stopTarget),
      runs' = runs.put(stopTarget, {
        ...r,
        phase: Finished,
        stopped: true,
      }),
      stopCli' = StopDone,
      stopTarget' = stopTarget,
      nextRunId' = nextRunId,
      nextPid' = nextPid,
      runCli1' = runCli1,
      runCli2' = runCli2,
      answerCli' = answerCli,
      answerTarget' = answerTarget,
    }
  }

  // Crash of `factory stop` right after writing RunStopped and before updating state.json
  action stopCrashMidMarkStopped = all {
    not(STATE_TERMINAL_BEFORE_EVENT),
    stopCli == WroteStoppedEvent,
    stopCli' = StopDone,
    runs' = runs,
    stopTarget' = stopTarget,
    nextRunId' = nextRunId,
    nextPid' = nextPid,
    runCli1' = runCli1,
    runCli2' = runCli2,
    answerCli' = answerCli,
    answerTarget' = answerTarget,
  }

  // Fixed path: under state.lock, verify !driverAlive and !phase.is_over(), commit
  // state.json terminal FIRST (blocking any adopt/wake/resume), then emit RunStopped.
  action stopDeadAtomicFixed = {
    nondet rid = runs.keys().oneOf()
    val r = runs.get(rid)
    all {
      LOCK_STOP_AND_WAKE,
      STATE_TERMINAL_BEFORE_EVENT,
      stopCli == StopIdle,
      r.phase != Finished,
      not(r.driverAlive),
      runs' = runs.put(rid, {
        ...r,
        phase: Finished,
        stopRequested: true,
        stopped: true,
        events: r.events.append(StopRequested).append(RunStopped),
      }),
      stopCli' = StopDone,
      stopTarget' = rid,
      nextRunId' = nextRunId,
      nextPid' = nextPid,
      runCli1' = runCli1,
      runCli2' = runCli2,
      answerCli' = answerCli,
      answerTarget' = answerTarget,
    }
  }

  // --- Driver process actions ---

  action driverFinishStopped = {
    nondet rid = runs.keys().oneOf()
    val r = runs.get(rid)
    all {
      r.driverAlive,
      r.phase != Finished,
      r.stopRequested,
      runs' = runs.put(rid, {
        ...r,
        phase: Finished,
        stopped: true,
        driverAlive: false,
        events: r.events.append(RunStopped),
      }),
      nextRunId' = nextRunId,
      nextPid' = nextPid,
      runCli1' = runCli1,
      runCli2' = runCli2,
      stopCli' = stopCli,
      stopTarget' = stopTarget,
      answerCli' = answerCli,
      answerTarget' = answerTarget,
    }
  }

  action driverFinishNormal = {
    nondet rid = runs.keys().oneOf()
    val r = runs.get(rid)
    all {
      r.driverAlive,
      r.phase == Building,
      not(r.stopRequested),
      runs' = runs.put(rid, {
        ...r,
        phase: Finished,
        stopped: false,
        driverAlive: false,
        events: r.events.append(RunFinished),
      }),
      nextRunId' = nextRunId,
      nextPid' = nextPid,
      runCli1' = runCli1,
      runCli2' = runCli2,
      stopCli' = stopCli,
      stopTarget' = stopTarget,
      answerCli' = answerCli,
      answerTarget' = answerTarget,
    }
  }

  // Live driver crashes (SIGKILL / OOM / machine reboot) mid-run.
  action driverCrash = {
    nondet rid = runs.keys().oneOf()
    val r = runs.get(rid)
    all {
      r.driverAlive,
      r.phase != Finished,
      runs' = runs.put(rid, {
        ...r,
        driverAlive: false,
      }),
      nextRunId' = nextRunId,
      nextPid' = nextPid,
      runCli1' = runCli1,
      runCli2' = runCli2,
      stopCli' = stopCli,
      stopTarget' = stopTarget,
      answerCli' = answerCli,
      answerTarget' = answerTarget,
    }
  }

  action step = any {
    runCli1Check,
    runCli1Create,
    runCli2Check,
    runCli2Create,
    resumeDeadRun,
    answerCheckUnlocked,
    answerWakeSpawn,
    stopWhileDriverAlive,
    stopObserveDeadUnlocked,
    stopWriteEventFirst,
    stopCommitStateAfterEvent,
    stopCrashMidMarkStopped,
    stopDeadAtomicFixed,
    driverFinishStopped,
    driverFinishNormal,
    driverCrash,
  }

  // ======================== SAFETY INVARIANTS ========================

  // 1. At most one non-terminal run ever exists for a feature.
  val atMostOneOpenRun: bool = openRunIds.size() <= 1

  // 2. A Finished run never has a live driver still operating on it.
  val noLiveDriverOnFinishedRun: bool =
    runs.keys().forall(id => {
      val r = runs.get(id)
      r.phase == Finished implies not(r.driverAlive)
    })

  // 3. In events.jsonl, once RunStopped or RunFinished is written, no event follows it.
  val noEventsAfterTerminalEvent: bool =
    runs.keys().forall(id => noEventAfterTerminal(runs.get(id).events))

  // 4. A run never records both RunStopped and RunFinished.
  val singleTerminalKind: bool =
    runs.keys().forall(id => {
      val evts = runs.get(id).events
      not(hasEvent(evts, RunStopped) and hasEvent(evts, RunFinished))
    })

  val allSafetyInvariants: bool = all {
    atMostOneOpenRun,
    noLiveDriverOnFinishedRun,
    noEventsAfterTerminalEvent,
    singleTerminalKind,
  }

  // ============== ANTI-VACUITY REACHABILITY WITNESSES ==============
  // Every witness MUST be reachable (`quint run --observation=...`), proving
  // the fixed protocol actually progresses and isn't trivially safe via deadlock.

  val reachedFinishedNormally: bool =
    runs.keys().exists(id => {
      val r = runs.get(id)
      r.phase == Finished and not(r.stopped) and hasEvent(r.events, RunFinished)
    })

  val reachedStoppedCleanly: bool =
    runs.keys().exists(id => {
      val r = runs.get(id)
      r.phase == Finished and r.stopped and hasEvent(r.events, RunStopped)
    })

  val reachedCrashAndResume: bool =
    runs.keys().exists(id => {
      val r = runs.get(id)
      val resumes = r.events.foldl(0, (n, e) => if (e == RunResumed) n + 1 else n)
      resumes >= 2 and r.phase == Finished and not(r.stopped)
    })
}

// Instance 1: Today's code (reproduces live races!)
module orchestrator_current {
  import orchestrator_protocol(
    USE_FEATURE_CREATE_LOCK = false,
    LOCK_STOP_AND_WAKE = false,
    STATE_TERMINAL_BEFORE_EVENT = false
  ).*
}

// Instance 2: Fixed protocol (all invariants hold!)
module orchestrator_fixed {
  import orchestrator_protocol(
    USE_FEATURE_CREATE_LOCK = true,
    LOCK_STOP_AND_WAKE = true,
    STATE_TERMINAL_BEFORE_EVENT = true
  ).*
}
