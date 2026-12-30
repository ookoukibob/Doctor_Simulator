// Bed and off-bed queue presentation. These are ordered display rows, not
// game actions: keep the Rust patient array/UID identity and timing untouched.
function buildHudQueueModel(view, patients) {
    const activeBySlot = new Map();
    let occupiedOutpatients = 0, occupiedWards = 0;
    const waiting = [], examining = [], referring = [];
    for (const patient of patients) {
        if (patient.status === 'active') {
            // Match existing first-patient-by-slot selection semantics.
            if (!activeBySlot.has(patient.slotKey)) activeBySlot.set(patient.slotKey, patient);
            if (patient.slotKey.startsWith('op-')) occupiedOutpatients++;
            if (patient.slotKey.startsWith('wd-')) occupiedWards++;
        } else if (patient.status === 'waiting') {
            waiting.push(patient);
        } else if (patient.status === 'examining') {
            examining.push(patient);
        } else if (patient.status === 'referring' && patient.pending_referral) {
            referring.push(patient);
        }
    }
    const beds = (prefix, count) => Array.from({length:count}, (_, offset) => {
        const index = offset + 1;
        const slotKey = prefix + String(index).padStart(2,'0');
        return {slotKey, index, patient:activeBySlot.get(slotKey) || null};
    });
    return {
        outpatients:beds('op-',view.outpatientCapacity), wards:beds('wd-',6),
        occupiedOutpatients, occupiedWards, waiting, examining, referring
    };
}

function renderHudBeds(model, shiftType, selectedUid) {
    return `
    <div class="right-slots">
      <div class="slot-section"><h3>${pixel('cross')}${shiftType === 'night' ? t('hud.er') : t('hud.outpatient')}<small>${model.occupiedOutpatients} / ${model.outpatients.length}</small></h3><div class="slot-grid ${shiftType === 'night' ? 'night-op-grid' : ''}">${model.outpatients.map(row=>renderSlotCell(row.slotKey,row.patient,row.index,selectedUid)).join('')}</div></div>
      <div class="slot-section"><h3>${pixel('bed')}${t('hud.ward')}<small>${model.occupiedWards} / 6</small></h3><div class="slot-grid">${model.wards.map(row=>renderSlotCell(row.slotKey,row.patient,row.index,selectedUid)).join('')}</div></div>
    </div>
`;
}

function renderHudQueue(model) {
    return `
    <section class="exam-queue" id="examiningPatients" aria-labelledby="examQueueHeading">
      <h3 id="examQueueHeading">检查中 <small>${model.examining.length} 人</small></h3>
      <ul class="examining-patient-list" id="examiningPatientList" tabindex="0" aria-labelledby="examQueueHeading">${model.examining.map(patient => {
          const due = Math.max(...patient.pending_exams.map(exam => exam.due_at));
          return `<li data-examining-patient="${escapeHtml(patient.uid)}"><span>${escapeHtml(patient.name)}</span><span>预计 ${formatTime(due)} 完成</span></li>`;
      }).join('') || '<li class="exam-queue-empty">暂无检查中的患者</li>'}</ul>
      ${model.referring.length ? `<h3 id="referralQueueHeading">转介中 <small>${model.referring.length} 人</small></h3>
      <ul class="examining-patient-list" id="referringPatientList" tabindex="0" aria-labelledby="referralQueueHeading">
        ${model.referring.map(patient => `<li data-referring-patient="${escapeHtml(patient.uid)}"><span>${escapeHtml(patient.name)}</span><span>预计 ${formatTime(patient.pending_referral.due_at)} 完成</span></li>`).join('')}
      </ul>` : ''}
    </section>
`;
}

function renderSlotCell(slotKey, patient, index, selectedUid = gameState.selectedPatientId) {
    if (!patient) {
        return `<div class="slot-cell empty-slot" data-slot="${slotKey}"><span class="bed-code">${slotKey.slice(-2)}</span>${pixel(slotKey.startsWith('op-')?'cross':'bed')}空位</div>`;
    }
    const tier = patient.severityTier;
    const isSelected = selectedUid === patient.uid;
    const faceSvg = portrait(patient);
    let extraClass = `tier-${tier}`;
    const inSurgery = Boolean(patient.inSurgery && patient.surgeryState);
    const countdownPaused = inSurgery && patient.surgeryState.phase === 'operating';
    if (inSurgery) extraClass += ' in-surgery-slot';
    if (patient.critical && !patient.stabilized && !countdownPaused) extraClass += ' critical-flash';
    if (patient.isReturned) extraClass += ' returned-slot';
    if (isSelected) extraClass += ' selected';
    const followthrough = Boolean(patient.examOvertime && patient.exam_followthrough);
    // Mark the eligible patient's identity before the details drawer opens.
    // This identifies follow-through, not necessarily an executable order
    // (surgery and ward service can still temporarily block action).
    const stateLabel = inSurgery
        ? surgeryStageTiming(patient.surgeryState)
        : patient.label;
    const slotSubtitle = followthrough ? '检查续诊 · ' + stateLabel : stateLabel;
    const surgeryBadgeHtml = inSurgery ? `<span class="slot-surgery-badge">${surgeryStageName(patient.surgeryState.phase)}</span>` : '';
    return `<button type="button" aria-pressed="${isSelected}" class="slot-cell ${extraClass}" data-slot="${slotKey}" ${followthrough ? `data-exam-followthrough="true" aria-label="${escapeHtml(patient.name + ' · ' + getSlotLabel(slotKey) + ' · ' + slotSubtitle)}"` : ''} title="${escapeHtml(patient.name)} · ${escapeHtml(slotSubtitle)}">
<span class="bed-code">${slotKey.slice(-2)}${followthrough ? ' 续诊' : ''}</span>
${surgeryBadgeHtml}
${patient.critical && !patient.stabilized && !countdownPaused ? `<b class="bed-alert">${patient.deathCountdown}′</b>` : ''}
<span class="slot-face">${faceSvg}</span>
<span class="slot-name">${escapeHtml(patient.name)}</span>
<span class="slot-label">${escapeHtml(stateLabel)}</span>
      </button>`;
}

// The desktop workbench is not visible on the compact overview.
function placeExamQueue() {
    const queue = document.getElementById('examiningPatients');
    const workbench = document.getElementById('patientWorkbench');
    const beds = document.querySelector('.main-hud .right-slots');
    if (!queue || !workbench || !beds) return;
    if (isCompactViewport()) {
        if (queue.previousElementSibling !== beds) beds.after(queue);
    } else if (queue.parentElement !== workbench) {
        workbench.append(queue);
    }
}
