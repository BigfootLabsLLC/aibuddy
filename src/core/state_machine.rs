use super::ticket::TicketState;

pub fn can_transition(from: TicketState, to: TicketState) -> bool {
    use TicketState::*;
    matches!(
        (from, to),
        // Happy path
        (Open, Claimed)
            | (Claimed, InProgress)
            | (InProgress, Review)
            | (Review, Done)
            | (Review, Failed)
            | (Review, Verified)
            | (Review, Claimed) // rejection
            | (Verified, Done)
            // Any non-terminal state can go to Blocked
            | (Open, Blocked)
            | (Claimed, Blocked)
            | (InProgress, Blocked)
            | (Review, Blocked)
            | (Verified, Blocked)
            // Blocked returns to Claimed
            | (Blocked, Claimed)
            // Reopen: done/failed can go back to open
            | (Done, Open)
            | (Failed, Open)
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use TicketState::*;

    #[test]
    fn valid_happy_path() {
        assert!(can_transition(Open, Claimed));
        assert!(can_transition(Claimed, InProgress));
        assert!(can_transition(InProgress, Review));
        assert!(can_transition(Review, Done));
        assert!(can_transition(Review, Failed));
    }

    #[test]
    fn valid_verified_transitions() {
        assert!(can_transition(Review, Verified));
        assert!(can_transition(Verified, Done));
        assert!(can_transition(Verified, Blocked));
    }

    #[test]
    fn valid_rejection_transition() {
        assert!(can_transition(Review, Claimed));
    }

    #[test]
    fn valid_blocked_transitions() {
        assert!(can_transition(Open, Blocked));
        assert!(can_transition(Claimed, Blocked));
        assert!(can_transition(InProgress, Blocked));
        assert!(can_transition(Review, Blocked));
        assert!(can_transition(Verified, Blocked));
        assert!(can_transition(Blocked, Claimed));
    }

    #[test]
    fn terminal_states_can_reopen() {
        assert!(can_transition(Done, Open));
        assert!(can_transition(Failed, Open));
    }

    #[test]
    fn terminal_states_cannot_transition_to_other() {
        for to in [Claimed, InProgress, Review, Verified, Blocked, Done, Failed] {
            assert!(!can_transition(Done, to), "Done -> {to:?} should be invalid");
        }
        for to in [Claimed, InProgress, Review, Verified, Blocked, Done, Failed] {
            assert!(
                !can_transition(Failed, to),
                "Failed -> {to:?} should be invalid"
            );
        }
    }

    #[test]
    fn terminal_states_cannot_block() {
        assert!(!can_transition(Done, Blocked));
        assert!(!can_transition(Failed, Blocked));
    }

    #[test]
    fn invalid_backwards_transitions() {
        assert!(!can_transition(Claimed, Open));
        assert!(!can_transition(InProgress, Claimed));
        assert!(!can_transition(Review, InProgress));
        assert!(!can_transition(Verified, Review));
    }

    #[test]
    fn invalid_skip_transitions() {
        assert!(!can_transition(Open, InProgress));
        assert!(!can_transition(Open, Review));
        assert!(!can_transition(Open, Done));
        assert!(!can_transition(Open, Verified));
        assert!(!can_transition(Claimed, Review));
        assert!(!can_transition(Claimed, Done));
        assert!(!can_transition(Claimed, Verified));
        assert!(!can_transition(InProgress, Done));
        assert!(!can_transition(InProgress, Verified));
    }

    #[test]
    fn self_transitions_invalid() {
        for state in [Open, Claimed, InProgress, Review, Verified, Blocked, Done, Failed] {
            assert!(
                !can_transition(state, state),
                "{state:?} -> {state:?} should be invalid"
            );
        }
    }
}
