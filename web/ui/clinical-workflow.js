// Read-only Web projection of the engine's stable eligibility contract.
// Visible catalog/history rows do not grant a clinical action. The engine
// still validates every submitted action, including corrective feedback.
const REQUIREMENT_CODE = Object.freeze({
    diagnosis:'diagnosis_required',
    correctDiagnosis:'correct_diagnosis_required',
    interview:'informant_interview_required',
    initialTreatmentStability:'initial_treatment_stability_required',
    admission:'admission_required',
    initialMonitoring:'initial_monitoring_required',
    reassessmentExam:'reassessment_exam_required',
    wardRenalReport:'ward_renal_report_required',
    wardAbgReport:'ward_abg_report_required',
    wardOtherReport:'ward_other_report_required'
});

function clinicalRequirements(section) {
    const labels = Array.isArray(section?.missing) ? section.missing : [];
    const coded = Array.isArray(section?.missingCodes);
    const codes = coded ? section.missingCodes : [];
    return {
        labels,
        pending: coded ? codes.length > 0 : labels.length > 0,
        has: code => codes.includes(code)
    };
}

function clinicalActionBlock(p, kind) {
    return p?.actionBlocks?.[kind] || '';
}
// Map button IDs to engine commands so the UI uses the same eligibility rules.
const clinicalButtonKinds = Object.freeze({
    btnInterview:'interview', btnPhysicalExam:'physical', btnExam:'exam',
    btnDiag:'diagnosis', btnDrug:'drug', btnDevice:'device', btnConsult:'consult',
    btnSurgery:'surgery', btnTransfer:'admit', btnCareJump:'care',
    btnWardPlan:'ward_plan', btnReassessment:'reassess',
    btnFinishDiagnosis:'discharge', btnDischarge:'discharge'
});
function clinicalButtonBlock(p, actionId) {
    return clinicalActionBlock(p, clinicalButtonKinds[actionId]);
}
function clinicalActionAttr(p, kind, fallback = '') {
    const reason = clinicalActionBlock(p, kind);
    return reason ? `disabled title="${escapeHtml(reason)}"` : fallback;
}

function clinicalWorkflowView(p) {
    const options = p?.options || {};
    const policy = options.treatment || {};
    const ward = options.wardPlan || null;
    const reassessment = options.reassessment || null;
    // Real C1 views always carry drugBlockReason (null means no blocker).
    // If a narrow non-medication/chart consumer lacks that projection, retain
    // its descriptive status; never reconstruct requirement codes from text.
    const typed = Object.hasOwn(policy, 'drugBlockReason');
    const reason = policy.drugBlockReason ?? null;
    const inactive = p?.status !== 'active' || reason === 'inactive';
    const inSurgery = reason === 'surgery' || (!typed && Boolean(p?.inSurgery));
    const wardInProgress = reason === 'ward_in_progress' || (!typed && Boolean(ward?.until));
    const completed = reason === 'completed' ||
        (!typed && (ward ? Boolean(ward.complete) : p?.outcome === 'improved'));
    const actionLocked = inactive || inSurgery || wardInProgress;
    const care = Boolean(options.care?.length && !options.careFallback);
    const careRequirements = clinicalRequirements(options.careRequirements);
    const careDeadlineRisk = care && Boolean(p?.critical && !p.stabilized) &&
        Number.isFinite(p.deathCountdown) && p.deathCountdown > 0 &&
        Number.isFinite(options.careMinutes) && options.careMinutes >= p.deathCountdown;
    return {
        policy, ward, reassessment, reason, inactive, inSurgery, wardInProgress, completed, actionLocked,
        care, careRequirements, careDeadlineRisk,
        canOpenCare: !actionLocked && !clinicalActionBlock(p, "care") && Boolean(options.care?.length) &&
            (p?.outcome !== 'improved' || Boolean(options.careFallback)),
        canOrderDrug: !actionLocked && !clinicalActionBlock(p, "drug") && policy.canOrderDrug === true,
        canOrderDevice: !actionLocked && !clinicalActionBlock(p, "device") && policy.canOrderDevice === true,
        canOrderWardConsult: !actionLocked && !clinicalActionBlock(p, "consult") && policy.canOrderConsult === true,
        wardMedication: reason === 'ward_plan' || (!typed && Boolean(ward && !completed && !wardInProgress)),
        noOrdinaryRoute: reason === 'no_route' || (!typed && policy.hasDrugRoute === false),
        medicationRequirements: clinicalRequirements(policy),
        wardRequirements: clinicalRequirements(ward),
        reassessmentRequirements: clinicalRequirements(reassessment),
        // Offered ward/reassessment choices can deliberately be submitted
        // before missing requirements are met: the engine grants correction
        // feedback instead of pretending an early order completed treatment.
        canSubmitWard: !actionLocked && !clinicalActionBlock(p, "ward_plan") && Boolean(ward && !ward.complete && ward.choices?.length),
        canSubmitReassessment: !actionLocked && !clinicalActionBlock(p, "reassess") && Boolean(reassessment?.choices?.length && !p?.reassessment_result)
    };
}

// The published canOrderConsult flag is the staged ward gate only. Ordinary
// consultation is based on the player's selected diagnosis/department, not
// the hidden answer or the staged flag. Retain that distinct public contract.
function clinicalConsultView(p, department, access = clinicalWorkflowView(p)) {
    if (access.inactive) return {allowed:false, reason:'inactive'};
    if (access.inSurgery) return {allowed:false, reason:'surgery'};
    if (clinicalActionBlock(p, 'consult')) return {allowed:false, reason:'state_blocked'};
    if (!p.diagnosisId) return {allowed:false, reason:'diagnosis'};
    const diagnosis = p.caseData.diagnosisOptions.find(o => o.id === p.diagnosisId);
    if (access.ward) {
        return {allowed: Boolean(diagnosis && access.canOrderWardConsult),
            reason: access.canOrderWardConsult && diagnosis ? 'ward_allowed' : 'ward_unavailable', diagnosis};
    }
    if (p.consultCompleted) return {allowed:false, reason:'completed'};
    if (!diagnosis || diagnosis.primaryDept === department) return {allowed:false, reason:'same_department'};
    return {allowed:true, reason:'cross_department', diagnosis};
}

// There is no new public surgery eligibility enum in the C1 view: retain
// the existing admission/critical presentation rule; offered IDs and
// authoritative rejection remain in the engine.
function clinicalSurgeryView(p, access = clinicalWorkflowView(p)) {
    if (access.inactive) return {allowed:false, reason:'inactive'};
    if (access.inSurgery) return {allowed:false, reason:'in_surgery'};
    if (access.wardInProgress) return {allowed:false, reason:'ward_in_progress'};
    if (clinicalActionBlock(p, 'surgery')) return {allowed:false, reason:'state_blocked'};
    // An offered option is not an indication, but an empty menu is not an action.
    if (!p.options?.surgery?.length) return {allowed:false, reason:'no_options'};
    const inWard = Boolean(p.slotKey && p.slotKey.startsWith('wd-'));
    return inWard || p.critical
        ? {allowed:true, reason:'ok'}
        : {allowed:false, reason:'needs_admission'};
}
