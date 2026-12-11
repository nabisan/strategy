# Stops and trails in Own and in the text

- STATUS: CLOSED
- PRIORITY: 80

venue v0.4.0 adds `OrderKind::Stop` and `Trail` and `OrderEvent::Triggered`
(its task 20261206-280004).

`Own` keeps a held stop as a working order under its coid. `Amended` moves a
stop's trigger and leaves a trail's kind as it is. `Triggered` turns
`Mine.kind` into the limit or market order the stop runs as, the same rule
`venue::orders` uses, so a later amend of the fired order reads as a limit
price. `Input`, `Action` and `Ctx` do not change.

tests/strategy/stops.rs holds the two transcripts; the 11 earlier ones are
unchanged.
