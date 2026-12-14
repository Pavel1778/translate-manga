# Export during document switching report

## Status: NOT TESTED (this stage)
Export is atomic and cancellable (Stage 3) and reads the live document at
command time; export runs in `spawn_blocking` and holds the document lock. A
concurrent tab switch during export was not driven in the GUI this stage, so
cross-document export isolation under switching is NOT TESTED. Recommend an
immutable per-document export snapshot as the next hardening step.
