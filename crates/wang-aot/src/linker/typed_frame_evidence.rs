use serde::Deserialize;
use sha2::{Digest, Sha256};

const SCHEMA: &str = "wang-win64-scalar-frame-production-receipt/1";
const ROLE_NAME: &str = "win64-msvc-typed-scalar-frame-fs";
const MAX_RECEIPT_BYTES: usize = 16 * 1024;
const INVALID: &str = "E_TYPED_TASK_EXECUTOR: missing or inconsistent native scalar frame producer evidence";

pub(super) type Sha = [u8; 32];
const ZERO: Sha = [0; 32];

pub(super) struct Approval {
    pub(super) receipt_sha256: Sha,
    pub(super) reviewed_source_inputs_sha256: Sha,
    pub(super) approved_tool_closure_sha256: Sha,
    /// Measured driver and loaded-module closure for MASM, MSVC, Python.
    pub(super) approved_tool_roles_sha256: [Sha; 3],
}

/// Immutable build-source authority. The independent pinned review record
/// is mandatory in addition to both measured product objects.
pub(super) struct FrozenRole {
    pub(super) off: &'static [u8],
    pub(super) on: &'static [u8],
    pub(super) receipt: &'static [u8],
    pub(super) approval: Approval,
}

impl FrozenRole {
    pub(super) fn evidenced_on(self, stock: &[u8]) -> Result<&'static [u8], &'static str> {
        verify(self.off, self.on, stock, self.receipt, &self.approval)?;
        Ok(self.on)
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Receipt {
    schema: String,
    role: String,
    state: String,
    reviewed_source_inputs_sha256: Sha,
    approved_tool_closure_sha256: Sha,
    stages: [Stage; 5],
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Stage {
    name: String,
    tool_role: String,
    completed: bool,
    exit_status: i32,
    inputs_before_sha256: Sha,
    inputs_after_sha256: Sha,
    observed_tool_and_modules_sha256: Sha,
    argv_cwd_environment_sha256: Sha,
    evidence_sha256: Sha,
    local_include_trace_sha256: Option<Sha>,
    merge_inputs: Option<[Sha; 2]>,
    output_bytes: u64,
    output_sha256: Sha,
}

fn sha(bytes: &[u8]) -> Sha {
    Sha256::digest(bytes).into()
}

fn verify(off: &[u8], on: &[u8], stock: &[u8], receipt: &[u8], approval: &Approval)
    -> Result<(), &'static str>
{
    // No observed paths, process state, or runtime-supplied credentials.
    // The pinned receipt is an input to admission, not proof by itself that
    // an executor actually observed those events.
    if off.is_empty() || off != stock || on.is_empty() || on == stock
        || receipt.len() > MAX_RECEIPT_BYTES || sha(receipt) != approval.receipt_sha256
        || approval.reviewed_source_inputs_sha256 == ZERO
        || approval.approved_tool_closure_sha256 == ZERO
    {
        return Err(INVALID);
    }
    let receipt: Receipt = serde_json::from_slice(receipt).map_err(|_| INVALID)?;
    if receipt.schema != SCHEMA || receipt.role != ROLE_NAME || receipt.state != "complete"
        || receipt.reviewed_source_inputs_sha256 != approval.reviewed_source_inputs_sha256
        || receipt.approved_tool_closure_sha256 != approval.approved_tool_closure_sha256
    {
        return Err(INVALID);
    }

    let expected = [
        ("stack", "masm", 0, false), ("off.compile", "msvc", 1, true), ("on.compile", "msvc", 1, true),
        ("off.merge", "python", 2, false), ("on.merge", "python", 2, false),
    ];
    for (i, (stage, (name, tool, tool_index, compile))) in receipt.stages.iter().zip(expected).enumerate() {
        if stage.name != name || stage.tool_role != tool || !stage.completed || stage.exit_status != 0
            || stage.inputs_before_sha256 != approval.reviewed_source_inputs_sha256
            || stage.inputs_after_sha256 != approval.reviewed_source_inputs_sha256
            || stage.observed_tool_and_modules_sha256 == ZERO
            || stage.observed_tool_and_modules_sha256 != approval.approved_tool_roles_sha256[tool_index]
            || stage.argv_cwd_environment_sha256 == ZERO
            || stage.evidence_sha256 == ZERO || stage.output_bytes == 0 || stage.output_sha256 == ZERO
            || (compile && stage.local_include_trace_sha256.is_none_or(|trace| trace == ZERO))
            || (!compile && stage.local_include_trace_sha256.is_some())
            || receipt.stages[..i].iter().any(|earlier| earlier.evidence_sha256 == stage.evidence_sha256)
        {
            return Err(INVALID);
        }
    }
    let [stack, off_compile, on_compile, off_merge, on_merge] = &receipt.stages;
    if stack.merge_inputs.is_some() || off_compile.merge_inputs.is_some() || on_compile.merge_inputs.is_some()
        || off_compile.output_sha256 == on_compile.output_sha256
        || off_merge.merge_inputs != Some([off_compile.output_sha256, stack.output_sha256])
        || on_merge.merge_inputs != Some([on_compile.output_sha256, stack.output_sha256])
        || off_merge.output_bytes != off.len() as u64 || off_merge.output_sha256 != sha(off)
        || on_merge.output_bytes != on.len() as u64 || on_merge.output_sha256 != sha(on)
    {
        return Err(INVALID);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{json, Value};

    const OFF: &[u8] = b"test OFF";
    const ON: &[u8] = b"test ON";
    const INPUTS: Sha = [1; 32];
    const TOOLS: Sha = [2; 32];
    const TOOL_ROLES: [Sha; 3] = [[3; 32], [4; 32], [5; 32]];

    fn fixture() -> Value {
        let stage = |name: &str, tool: &str, ordinal: u8, product: &[u8], inputs: Option<[Sha; 2]>| {
            let tool_closure = match tool { "masm" => TOOL_ROLES[0], "msvc" => TOOL_ROLES[1], _ => TOOL_ROLES[2] };
            let argv_cwd_environment = [6u8; 32];
            let stage_evidence = [ordinal; 32];
            let include_trace = (tool == "msvc").then_some([7u8; 32]);
            json!({
            "name": name, "tool_role": tool, "completed": true, "exit_status": 0,
            "inputs_before_sha256": INPUTS, "inputs_after_sha256": INPUTS,
            "observed_tool_and_modules_sha256": tool_closure, "argv_cwd_environment_sha256": argv_cwd_environment,
            "evidence_sha256": stage_evidence, "local_include_trace_sha256": include_trace,
            "merge_inputs": inputs, "output_bytes": product.len(), "output_sha256": sha(product)
            })
        };
        let stack = b"stack";
        let off_compile = b"without frame";
        let on_compile = b"with frame";
        json!({
            "schema": SCHEMA, "role": ROLE_NAME, "state": "complete",
            "reviewed_source_inputs_sha256": INPUTS, "approved_tool_closure_sha256": TOOLS,
            "stages": [
                stage("stack", "masm", 10, stack, None),
                stage("off.compile", "msvc", 11, off_compile, None),
                stage("on.compile", "msvc", 12, on_compile, None),
                stage("off.merge", "python", 13, OFF, Some([sha(off_compile), sha(stack)])),
                stage("on.merge", "python", 14, ON, Some([sha(on_compile), sha(stack)]))
            ]
        })
    }

    fn approval(receipt: &[u8]) -> Approval {
        Approval {
            receipt_sha256: sha(receipt), reviewed_source_inputs_sha256: INPUTS,
            approved_tool_closure_sha256: TOOLS, approved_tool_roles_sha256: TOOL_ROLES,
        }
    }

    fn checked(value: &Value) -> Result<(), &'static str> {
        let receipt = serde_json::to_vec(value).unwrap();
        verify(OFF, ON, OFF, &receipt, &approval(&receipt))
    }

    #[test]
    fn scalar_frame_receipt_binds_both_outputs_and_independent_review() {
        let receipt = serde_json::to_vec(&fixture()).unwrap();
        let pin = approval(&receipt);
        verify(OFF, ON, OFF, &receipt, &pin).unwrap();
        assert!(verify(OFF, ON, b"changed stock", &receipt, &pin).is_err());
        assert!(verify(OFF, b"changed ON", OFF, &receipt, &pin).is_err());
        let mut changed_review = approval(&receipt);
        changed_review.receipt_sha256[0] ^= 1;
        assert!(verify(OFF, ON, OFF, &receipt, &changed_review).is_err());
        changed_review = approval(&receipt);
        changed_review.approved_tool_closure_sha256 = [9; 32];
        assert!(verify(OFF, ON, OFF, &receipt, &changed_review).is_err());
    }

    #[test]
    fn scalar_frame_receipt_rejects_plan_only_or_detached_stage_evidence() {
        let mut plan = fixture();
        plan["state"] = json!("inputs-only");
        assert!(checked(&plan).is_err());
        let mut failed = fixture();
        failed["stages"][2]["completed"] = json!(false);
        assert!(checked(&failed).is_err());
        let mut changed_source = fixture();
        changed_source["stages"][2]["inputs_after_sha256"] = json!(sha(b"changed sources"));
        assert!(checked(&changed_source).is_err());
        let mut changed_tool = fixture();
        changed_tool["stages"][2]["observed_tool_and_modules_sha256"] = json!(TOOL_ROLES[0]);
        assert!(checked(&changed_tool).is_err());
        let mut swapped = fixture();
        swapped["stages"].as_array_mut().unwrap().swap(3, 4);
        assert!(checked(&swapped).is_err());
        let mut unbound_merge = fixture();
        unbound_merge["stages"][4]["merge_inputs"][0] = json!(sha(b"not the measured ON compile"));
        assert!(checked(&unbound_merge).is_err());
    }
}
