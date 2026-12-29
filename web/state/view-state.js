// Rust 持有游戏状态。界面只保留导航、当前选中项和通知动画，便于沿用网页版模板。
let snapshot;
let DRUGS, DEVICES, DEPARTMENTS, SURGERIES, ABBREV_TIPS;
const gameState = {
    screen: 'menu', settings: {}, patients: [], notifications: [],
    selectedPatientId: null, extractedNotifId: null,
    lastNoticeId: 0, lastSeenNoticeId: 0, readNoticeIds: new Set()
};

function getCaseById(id) {
    return snapshot.cases.find(c => c.id === id);
}

function displayOrders(ids, catalog) {
    return ids.map(id => catalog.find(item => item.id === id)?.displayName || id).join('、');
}

function surgeryPresentation(p) {
    return {choices:p.options.surgery, hasSurgicalIndication:p.options.surgery.some(c => c.hint)};
}

// This is a live workflow label, not the case author's intake description.
// Only use patient state and options visible to the player, never answer keys.
function visitStageLabel(p, options, chiefComplaint) {
    switch (p.status) {
        case 'discharged': return '已出院';
        case 'transferred_out': return '已转科';
        case 'deceased': return '已死亡';
        case 'left': return '已离院';
        case 'examining': return '检查中';
        case 'referring': return '转介中';
        case 'waiting':
            if (p.referral_returning) return '转介已完成 · 等待回床';
            if (p.exam_returning) return '检查已完成 · 等待回床';
            break;
    }
    if (p.surgery_until > 0) return surgeryStageName(p.surgery_preparing ? 'preparing' : 'operating');
    if (p.ward_plan_due_at > 0) return '留观处置中';

    if (options.wardPlan?.complete) return '已完成留观处置';
    if (options.wardPlan && (p.correct === true || p.outcome)) return '留观处置待完成';
    if (p.outcome === 'worsened') return '病情加重 · 待重新处置';
    if (p.unstable && p.wrong_surgeries > 0) return '术后病情不稳 · 待重新处置';
    if (p.outcome === 'relapsed') return '病情再次不稳 · 待重新处置';
    if (p.outcome === 'improved') {
        if (options.reassessment && !options.reassessment.fallback && !p.reassessment_result)
            return '首轮处置完成 · 待留观复评';
        // An offered operation is not an indication. Respect hints-off mode.
        if (!p.surgery_done && options.surgery?.some(choice => choice.hint))
            return '首轮处置完成 · 待评估手术';
        return p.first_treatment_credit ? '已完成补救处置' : '已完成首轮处置';
    }
    if (p.drugs_confirmed || p.devices_confirmed) return '医嘱待补齐';
    if (p.outcome === 'partial') return '处置未完成';
    if (p.surgery_done) return '手术已完成';
    if (p.correct === true) return '已确认诊断 · 待处置';
    if (p.correct === false) return '诊断待复核';

    const chief = (chiefComplaint || '').replace(/[「」]/g, '').trim();
    return chief.length > 14 ? chief.slice(0, 14) + '…' : (chief || '待接诊');
}

// These legacy exercises use the same disease name in the quote, exam
// reports and referral text. Identify the literal template, never the answer
// key. Keep the original available explicitly and preserve all scored IDs.
function practiceView(data, exams, options) {
    const name = data.id.startsWith('add_') &&
        /^「我担心是(.+)，希望先把危险情况排除。」$/.exec(data.patientStatement)?.[1];
    if (!name) return null;
    const mask = value => typeof value === 'string' ? value.replaceAll(name, '〔题设病名〕') : value;
    const reports = rows => rows.map(row => ({...row, result:mask(row.result)}));
    const care = rows => rows?.map(row => ({...row, label:mask(row.label)}));
    const chart = Object.fromEntries(Object.entries(data.formalChart).map(([key,value]) => [key,mask(value)]));
    const record = {...data, formalChart:chart, interview:{...data.interview,text:mask(data.interview.text)},
        exams:reports(data.exams), carePlan:care(data.carePlan), labelProgression:data.labelProgression.map(mask)};
    for (const key of ['title','chiefComplaint','patientStatement','initialLabel','medicalRecord','physicalExam','medicationNote','handoffTip'])
        record[key] = mask(data[key]);
    return {practiceDiagnosis:name, caseData:record, examsDone:reports(exams), options:{...options,care:care(options.care)}};
}

function patientView(p, index) {
    const data = snapshot.cases[p.case];
    const surgery = getSurgeryById(p.surgery_id);
    const inSurgery = p.surgery_until > 0;
    const phase = p.surgery_preparing ? 'preparing' : 'operating';
    const completeAt = p.surgery_preparing ? p.surgery_prep_until : p.surgery_until;
    const options = snapshot.options[index];
    const practice = snapshot.phase === 'game' && !snapshot.settings.hintsEnabled && p.correct !== true
        ? practiceView(data, p.exams, options) : null;
    return {
        ...p, uid: String(index), caseData: data, options,
        actionBlocks: snapshot.patientActionBlocks?.[index], examOvertime: snapshot.exam_overtime,
        visitMinutes: p.visit, sex: data.sex, slotKey: p.slot,
        label: visitStageLabel(p, options, practice ? '处置练习' : data.chiefComplaint) + (p.variant > 0 ? '（变体）' : ''),
        faceId: p.face, severityTier: p.severity, deathCountdown: p.countdown,
        needsAdmission: p.needs_admission, isReturned: p.returns > 0,
        hasSeenPhysicalExam: p.physical, examsDone: p.exams,
        diagnosisId: p.diagnosis, diagnosisCorrect: p.correct,
        drugsUsed: p.drugs, devicesUsed: p.devices,
        settledDrugs: Array.isArray(p.settled_drugs) ? p.settled_drugs : [],
        settledDevices: Array.isArray(p.settled_devices) ? p.settled_devices : [],
        settledScore: Number(p.settled_score) || 0,
        drugsConfirmed: p.drugs_confirmed, devicesConfirmed: p.devices_confirmed,
        treatmentTier: p.treatment_tier || '',
        treatedWrongDx: !!p.treated_wrong_dx,
        consultCompleted: p.consulted, lastCompletenessReport: p.report,
        inSurgery, surgeryResolved: p.surgery_done,
        surgeryState: inSurgery ? {
            displayName:surgery?.displayName || p.surgery_id, phase, completeAt,
            remainingMinutes:Math.max(0, completeAt - snapshot.now)
        } : null,
        surgeryHistory: p.surgery_history,
        ...practice
    };
}

function syncView(view) {
    snapshot = view;
    DRUGS = view.drugs;
    DEVICES = view.devices;
    DEPARTMENTS = view.departments;
    SURGERIES = view.surgeries;
    ABBREV_TIPS = view.abbreviations;
    const shiftType = view.level % 2 ? 'day' : 'night';
    const patients = view.patients.map(patientView);
    Object.assign(gameState, {
        caseDataLoaded: view.cases.length > 0,
        mode: view.mode, department: view.department, difficulty: view.difficulty,
        shiftType, shiftNumber: view.level, gameMinutes: view.now,
        overtimeActive: view.overtime || view.exam_overtime,
        rescueOvertime: view.overtime,
        examOvertime: view.exam_overtime,
        patients, waitingQueue: patients.filter(p => p.status === 'waiting'),
        score: view.score, shiftRating: view.rating, endedEarly: view.early,
        usedHintsThisShift: view.used_hints, handoffTips: view.tips,
        deaths: view.stats.deaths, returnHospitalCount: view.stats.returns,
        successfulSurgeries: view.stats.successful_surgeries, wrongSurgeries: view.stats.wrong_surgeries,
        redundantSurgeries: view.stats.redundant_surgeries,
        activeRunSnapshot: view.phase === 'game' ? {department:view.department, shiftType, gameMinutes:view.now} : null,
        encyclopedia: buildEncyclopediaCollection(view)
    });
    if (!getSelectedPatient()) gameState.selectedPatientId = null;
}
