"""Aggregate a cleaning decision into safe | needs_review | rejected | restored."""
def gate(seg, rest):
    if not seg.get("safe"):
        return "needs_review"
    if rest.get("status") == "safe":
        return "restored"
    if rest.get("status") == "rejected":
        return "rejected"
    return "needs_review"
