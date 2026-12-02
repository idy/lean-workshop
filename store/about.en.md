# Lean Workshop

A puzzle game about broken machines, and a gentle way into [Lean 4](https://lean-lang.org), the language for writing programs and proving them right. Made for children and grown-ups to play together, a few minutes a level.

## Three places on the map

- **Journey.** Two stations, twelve levels. Fix a lamp by changing its rule cards, fill in a missing piece of code, find the gremlin's counterexample, and prove things with proof cards: `cases`, `rfl`, `decide`, `rw`. The goal panel shows what is left to prove after every card. Lemmas you prove go into your backpack and come back in later levels.
- **Museum.** Twelve proofs to play step by step: from "not not" and adding zero to De Morgan's law, young Gauss's sum and the barber paradox, each with a picture that moves as the proof does.
- **Workshop.** Build your own type, give it a rule, state a property and prove it. A small checker on the handheld decides it, and you can export your machine as a `.lean` file.

## Real Lean, on a handheld

The handheld can't run Lean itself, so Lean runs ahead of time: for every level it tries every card from every state it can reach and records what it says. What you see in the game is what the Lean compiler (version 4.36) answered. Kaka the robot explains it in plain words; press X to read Lean's own.

## Tips

- Press Y in a level to try the machine before asking Lean.
- Stuck? START gives a hint, then a bigger one. Three stars need no hints.
- Settings (START on the map) turn off screen shaking and confetti, or show Lean's messages instead of Kaka's.

## Credits

Code, art and levels by idy, MIT licensed. Built with [rayui](https://github.com/gizlet/rayui) and raylib. Fonts: Inter and Space Grotesk (SIL OFL), JuliaMono (SIL OFL), Droid Sans Fallback (Apache 2.0).
