/-
Explores what a set of tactic cards can do to a goal, with Lean itself.

`LW.explore` starts from a statement and applies every card to every state it
reaches, breadth first, up to a depth and a node limit. Each state is the list
of open goals as Lean prints them; states that print alike are one node. Each
edge records the state a card leads to, or Lean's error. `LW.walk` runs a
fixed list of steps and records the goals after each one, for the museum.

The game ships the resulting JSON and never runs Lean itself.
-/
import Lean

open Lean Elab Meta Term Command

namespace LW

/-- The width Lean wraps goals to: the code panel's columns at 640×480. -/
def width : Nat := 34

def ppGoals (gs : List MVarId) : MetaM (Array String) :=
  gs.toArray.mapM fun g => return (← Meta.ppGoal g).pretty width

def rtrim (s : String) : String := String.ofList (s.toList.reverse.dropWhile Char.isWhitespace).reverse

/-- Errors logged since the log was last reset, as text. -/
def loggedErrors : CoreM (Array String) := do
  let msgs := (← Core.getMessageLog).toList.filter (·.severity == .error)
  msgs.toArray.mapM fun m => return rtrim (← m.data.toString)

/-- The statement as a goal, with its first `intros` binders introduced under their own names. -/
def startGoal (stmt : String) (intros : Nat) : TermElabM MVarId := do
  let stx ← match Parser.runParserCategory (← getEnv) `term stmt with
    | .ok s => pure s
    | .error e => throwError "cannot parse statement {stmt}: {e}"
  let ty ← Term.elabType stx
  Term.synthesizeSyntheticMVarsNoPostponing
  let ty ← instantiateMVars ty
  let g ← mkFreshExprMVar ty (kind := .syntheticOpaque)
  let (_, g) ← g.mvarId!.introNP intros
  return g

/-- Runs one tactic on the open goals: the goals left, or Lean's error. -/
def step (gs : List MVarId) (tac : String) : TermElabM (Except String (List MVarId)) := do
  let stx ← match Parser.runParserCategory (← getEnv) `tactic tac with
    | .ok s => pure s
    | .error e => return .error s!"parse error: {e}"
  Core.resetMessageLog
  let g0 :: _ := gs | return .error "no goals"
  try
    let left ← Term.withoutErrToSorry do
      Tactic.run g0 do
        Tactic.setGoals gs
        Tactic.evalTactic stx
        Tactic.pruneSolvedGoals
    let errs ← loggedErrors
    if h : 0 < errs.size then
      return .error errs[0]
    for g in left do
      if (← instantiateMVars (← g.getType)).hasSyntheticSorry then
        return .error "the goal contains an error"
    return .ok left
  catch e =>
    return .error (rtrim (← e.toMessageData.toString))

structure Node where
  goals : Array String
  depth : Nat
  edges : Array Json := #[]
deriving Inhabited

def nodeJson (n : Node) : Json :=
  Json.mkObj [("goals", toJson n.goals), ("depth", toJson n.depth), ("edges", Json.arr n.edges)]

/-- Breadth-first: every state the cards reach from the statement. -/
def exploreGraph (stmt : String) (intros : Nat) (cards : Array String) (maxDepth maxNodes : Nat) :
    TermElabM Json := do
  let g ← startGoal stmt intros
  let first ← ppGoals [g]
  let mut nodes : Array Node := #[{ goals := first, depth := 0 }]
  let mut saved : Array (Term.SavedState × List MVarId) := #[(← saveState, [g])]
  let mut index : Std.HashMap String Nat := {}
  index := index.insert (String.intercalate "\n\n" first.toList) 0
  let mut i := 0
  let mut truncated := false
  while i < nodes.size do
    let node : Node := nodes[i]!
    let some entry := saved[i]? | break
    let s : Term.SavedState := entry.1
    let gs : List MVarId := entry.2
    if gs.isEmpty || node.depth ≥ maxDepth then
      i := i + 1
      continue
    let mut edges := #[]
    for card in cards do
      s.restore
      match ← step gs card with
      | .error e => edges := edges.push (Json.mkObj [("error", e)])
      | .ok left =>
        let pp ← ppGoals left
        let key := String.intercalate "\n\n" pp.toList
        match index.get? key with
        | some j => edges := edges.push (Json.mkObj [("to", toJson j)])
        | none =>
          if nodes.size ≥ maxNodes then
            truncated := true
            edges := edges.push (Json.mkObj [("error", "too many states")])
          else
            let j := nodes.size
            index := index.insert key j
            nodes := nodes.push { goals := pp, depth := node.depth + 1 }
            saved := saved.push (← saveState, left)
            edges := edges.push (Json.mkObj [("to", toJson j)])
    nodes := nodes.set! i { node with edges := edges }
    i := i + 1
  s0restore saved
  return Json.mkObj [("nodes", Json.arr (nodes.map nodeJson)), ("truncated", toJson truncated)]
where
  s0restore (saved : Array (Term.SavedState × List MVarId)) : TermElabM Unit := do
    if h : 0 < saved.size then saved[0].1.restore

/-- Runs `steps` in order and records the goals after each; fails unless they prove the statement. -/
def walkSteps (stmt : String) (intros : Nat) (steps : Array String) : TermElabM Json := do
  let g ← startGoal stmt intros
  let mut gs := [g]
  let mut states := #[toJson (← ppGoals gs)]
  for tac in steps do
    match ← step gs tac with
    | .error e => throwError "step `{tac}` failed: {e}"
    | .ok left =>
      gs := left
      states := states.push (toJson (← ppGoals gs))
  unless gs.isEmpty do
    throwError "the steps leave {gs.length} goal(s) open"
  return toJson states

def writeJson (path : String) (j : Json) : IO Unit :=
  IO.FS.writeFile path (j.compress ++ "\n")

/-- For `#eval`: explore and write the graph to `path`. -/
def explore (path stmt : String) (intros : Nat) (cards : Array String) (maxDepth maxNodes : Nat) :
    CommandElabM Unit := do
  let j ← liftTermElabM (exploreGraph stmt intros cards maxDepth maxNodes)
  writeJson path j

/-- For `#eval`: walk the steps and write the states to `path`. -/
def walk (path stmt : String) (intros : Nat) (steps : Array String) : CommandElabM Unit := do
  let j ← liftTermElabM (walkSteps stmt intros steps)
  writeJson path j

end LW
