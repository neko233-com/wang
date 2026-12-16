use wang_core::driver::build_sources;
use wang_core::interp::deterministic_replay::{
    replay_scalar_frames, ScalarReplayFailure, ScalarReplayFrame, MAX_SCALAR_REPLAY_FRAMES,
};

#[test]
fn scalar_replay_stops_at_first_changed_frame_or_trap_without_fallback() {
    let project = build_sources(
        "main.wang",
        &[(
            "main.wang".into(),
            r#"
                fn never(n: int32) -> int32 { return 1 / n; }
                var must_not_initialize: int32 = never(0);
                @Deterministic
                fn step(state: int32, time_input: int32, random_input: int32) -> int32 {
                    let zero: int32 = 0;
                    if (time_input < zero) { return state - random_input; }
                    return state + time_input + random_input;
                }
                @Deterministic
                fn trap(state: int32, time_input: int32, random_input: int32) -> int32 {
                    return (state + random_input) / time_input;
                }
                @Deterministic
                fn delegated(state: int32, time_input: int32, random_input: int32) -> int32 {
                    return step(state, time_input, random_input);
                }
                fn ordinary(state: int32, time_input: int32, random_input: int32) -> int32 {
                    return state + time_input + random_input;
                }
                fn main() { never(0); }
            "#
            .into(),
        )],
    )
    .unwrap();
    // Prime the ordinary annotation refusal first: the replay compiler must
    // not reuse that cache or publish its graph into ordinary dispatch.
    let step = &project.functions["m0::step"];
    assert!(wang_core::ir::checked_scalar_register_graph(&project, step).is_none());
    let rows = [
        (1, -3, 8),
        (2, 4, 14),
        (-1, 3, 11),
        (0, 6, 17),
        (3, -4, 16),
        (-8, -3, 19),
        (5, 7, 31),
        (1, -2, 30),
    ]
    .map(
        |(time_input, random_input, expected_state)| ScalarReplayFrame {
            time_input,
            random_input,
            expected_state,
        },
    );
    let poison = || -> ScalarReplayFrame { panic!("replay pulled an out-of-scope frame") };
    for _ in 0..2 {
        let mut stream = rows.into_iter().chain(std::iter::once_with(poison));
        assert_eq!(
            replay_scalar_frames(&project, 0, "step", 10, rows.len(), &mut stream).unwrap(),
            30
        );
    }
    assert!(wang_core::ir::checked_scalar_register_graph(&project, step).is_none());
    let mut changed = rows;
    changed[2].random_input = 9;
    let mut stream = changed
        .into_iter()
        .take(3)
        .chain(std::iter::once_with(poison));
    assert!(matches!(
        replay_scalar_frames(&project, 0, "step", 10, rows.len(), &mut stream),
        Err(ScalarReplayFailure::Diverged {
            frame: 2,
            expected: 11,
            actual: 5,
        })
    ));
    let mut stream = std::iter::once(ScalarReplayFrame {
        time_input: 0,
        ..rows[0]
    })
    .chain(std::iter::once_with(poison));
    match replay_scalar_frames(&project, 0, "trap", 10, 2, &mut stream) {
        Err(ScalarReplayFailure::Trap {
            frame: 0,
            diagnostic,
        }) => {
            assert!(diagnostic.message.contains("division by zero"));
            assert!(diagnostic.span.is_some());
        }
        other => panic!("expected checked zero division, got {other:?}"),
    }
    for name in ["delegated", "ordinary"] {
        assert!(matches!(
            replay_scalar_frames(&project, 0, name, 10, 1, &mut std::iter::once_with(poison)),
            Err(ScalarReplayFailure::IneligibleFunction)
        ));
    }
    assert!(matches!(
        replay_scalar_frames(
            &project,
            0,
            "step",
            10,
            MAX_SCALAR_REPLAY_FRAMES + 1,
            &mut std::iter::once_with(poison)
        ),
        Err(ScalarReplayFailure::FrameLimit)
    ));
    assert!(matches!(
        replay_scalar_frames(&project, 0, "step", 10, 1, &mut std::iter::empty()),
        Err(ScalarReplayFailure::MissingFrame { frame: 0 })
    ));
}
