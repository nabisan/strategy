# Move to venue v0.3.1

- STATUS: CLOSED
- PRIORITY: 70
- TAGS: release

venue moves from rev b35b57a to v0.3.1 and ledger to rev a7e9cec, so that
strategy builds in one binary with venue_paper, matcher and venue_upstox
(roundtrip task 20261210-440002). The library is unchanged. The tests need
two lines: Caps has sep, and Out.close is a list. make check passes.
