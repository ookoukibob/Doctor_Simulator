// Read-only review of the selected patient, including prior-vs-current visit history.
function renderShiftReviewScreen(container) {
    const patients = gameState.patients || [];
    const entries = Array.isArray(snapshot?.doctor?.entries) ? snapshot.doctor.entries : [];
    const statusMap = {
        discharged: ['已出院', 'is-ok'],
        transferred_out: ['已转科', 'is-ok'],
        active: ['在院', ''],
        waiting: ['候诊', ''],
        examining: ['检查中', ''],
        referring: ['转介中', ''],
        left: ['候诊离开', 'is-bad'],
        deceased: ['死亡', 'is-bad'],
        dead: ['死亡', 'is-bad']
    };
    const nameOf = (list, id) => (list || []).find(item => item.id === id)?.displayName || id;
    const entriesFor = (p) => entries.filter(e => e.patient === p.name);
    const netFor = (p) => entriesFor(p).reduce((sum, e) => sum + (Number(e.delta) || 0), 0);

    const selected = patients.find(p => p.uid === gameState.reviewPatientUid) || patients[0] || null;
    if (selected) gameState.reviewPatientUid = selected.uid;

    const listHtml = patients.map(p => {
        const [stLabel, stCls] = statusMap[p.status] || [p.status || '未知', ''];
        const rep = p.lastCompletenessReport;
        const scoreText = rep?.totalScore != null
            ? (p.status === 'discharged' ? `${rep.totalScore}分` : `本次未结算 · 上次离院 ${rep.totalScore}分`)
            : '未结算';
        const net = netFor(p);
        const netCls = net > 0 ? 'review-pos' : net < 0 ? 'review-neg' : '';
        return `<li>
            <button type="button" class="review-list-item${selected && p.uid === selected.uid ? ' is-selected' : ''}" data-review-uid="${escapeHtml(p.uid)}">
                <div class="review-list-top">
                    <span>${escapeHtml(p.name)}</span>
                    <span class="review-status ${stCls}">${escapeHtml(stLabel)}</span>
                </div>
                <div class="review-list-sub">
                    <span>${p.age}岁${p.sex === 'female' ? '女' : '男'} · ${scoreText}</span>
                    <b class="${netCls}">${coinIcon()} ${signedPoints(net)}</b>
                </div>
            </button>
        </li>`;
    }).join('');

    let detailHtml = '<p class="empty-state">本班暂无患者记录。</p>';
    if (selected) {
        const p = selected;
        const c = p.caseData;
        const rep = p.lastCompletenessReport;
        // A same-record return retains its original discharge receipt for
        // accounting and history, not as a settlement of the live visit.
        const historicalReceipt = rep?.totalScore != null && p.status !== 'discharged';
        const pEntries = entriesFor(p);
        const pNet = netFor(p);
        const { drugs: finalDrugs, devices: finalDevices } = typeof effectivePatientOrders === 'function'
            ? effectivePatientOrders(p)
            : { drugs: p.drugsUsed || [], devices: p.devicesUsed || [] };
        const outcomeText = (typeof formatTreatmentFeedback === 'function' && formatTreatmentFeedback(p)) || '未结算治疗';
        // A mixed submission includes the disposition as well as the other
        // selected medicines. List both without suggesting the extra medicine
        // was effective; the treatment feedback and ledger explain the result.
        const medicationNames = displayDrugOrders(finalDrugs.filter(id => id !== 'no_drug'), c);
        const drugsList = finalDrugs.includes('no_drug')
            ? '暂不开药' + (medicationNames ? '；另选：' + medicationNames : '')
            : medicationNames || '无';
        const devicesList = finalDevices.map(id => nameOf(DEVICES, id)).join('、') || '无';
        const recExamIds = new Set((c.exams || []).map(e => e.id));
        const examPolicy = new Map((p.options.exam || []).map(e => [e.id, e]));
        const extraExamCount = new Set((p.examsDone || []).filter(e => examPolicy.get(e.id)?.countsAsWorkup).map(e => e.id)).size;
        const examsList = (p.examsDone || []).length
            ? (p.examsDone || []).map(e => {
                const policy = examPolicy.get(e.id);
                const tag = recExamIds.has(e.id) ? '推荐 · 计入检查分'
                    : policy?.standardizedScale ? '量表 · 不占额外排查额度'
                    : policy?.countsAsWorkup ? '额外排查 · 不单独计分' : '非推荐 · 不计分';
                const result = completedReportState(e) === 'missing' ? missingReportText(e) : e.result;
                return `${e.displayName}（${result}）[${tag}]`;
            }).join('；') + (extraExamCount > 2 ? `（注：额外排查 ${extraExamCount} 项，超出 2 项免扣额度已扣分）` : '')
            : '无';
        const surgeryOutcomeLabels = {
            success: '术后好转', redundant: '重复手术',
            unindicated: '无手术指征', wrong: '术式不当'
        };
        const surgeryList = (p.surgeryHistory || []).length
            ? p.surgeryHistory.map(s => s.summary || `${s.displayName || nameOf(SURGERIES, s.surgeryId || s.id)}（${surgeryOutcomeLabels[s.outcome] || '已记录'}）`).join('；')
            : '无';
        // The engine keeps the last actual correction even on a terminal
        // chart. Respect the same hints setting as the live chart; do not
        // reconstruct a presumed solution from the case answer or old receipt.
        const correction = p.clinical_feedback;
        const correctionText = correction?.text &&
            (gameState.settings?.hintsEnabled && correction.hint_text ? correction.hint_text : correction.text);

        let scoreHtml = `<p class="doctor-note">该患者未办理出院结算，无完整性单项报告。最终复杂度：${p.complexity}${p.isReturned ? ` · 恶化返院 ${p.returns} 次` : ''}。</p>`;
        if (rep && rep.totalScore != null) {
            const breakdown = (rep.breakdown || []).map(item => `
                <div class="completeness-row">
                    <div class="completeness-row-head">
                        <span class="completeness-row-title">${escapeHtml(item.label)}</span>
                        <span class="completeness-row-score">${item.score} / ${item.max}</span>
                    </div>
                    <div class="completeness-row-detail">${escapeHtml(stripCaseNotes(item.detail))}</div>
                </div>`).join('');
            const penalties = (rep.penalties || []).length
                ? `<div class="completeness-penalties"><h4>额外扣分项</h4>${rep.penalties.map(pen =>
                    `<div class="completeness-penalty-item"><span>${escapeHtml(pen.reason)}</span><span>-${pen.points} 分</span></div>`
                ).join('')}</div>` : '';
            scoreHtml = `
                ${historicalReceipt ? `<p class="doctor-note">本次返院后尚未重新结算。以下为上次离院（完整性 ${rep.totalScore} 分 · ${escapeHtml(rep.grade)}）的结算记录，非本次诊疗评分。</p>` : ''}
                ${historicalReceipt && rep.repeatFinish ? '<p class="doctor-note">上次为返院重结：仅更新评分，经济与压力不重复计入。</p>' : ''}
                ${renderDischargeReceipt(rep.receipt, rep)}
                <div class="completeness-list">${breakdown}</div>
                ${penalties}`;
        }

        const ledgerHtml = pEntries.length
            ? `<ul class="review-ledger">${pEntries.map(e => `
                <li>
                    <time>${formatTime(e.at)}</time>
                    <span>${escapeHtml(e.reason)}</span>
                    <b class="${e.delta > 0 ? 'review-pos' : e.delta < 0 ? 'review-neg' : ''}">${signedPoints(e.delta)}</b>
                </li>`).join('')}</ul>`
            : '<p class="doctor-note">本班无该患者的经济收支记录。</p>';

        detailHtml = `
            <div class="review-detail-head">
                ${portrait(p)}
                <div>
                    <h3>${escapeHtml(p.name)} · ${p.age}岁${p.sex === 'female' ? '女' : '男'}</h3>
                    <p>病例：${escapeHtml(c.title || '—')}</p>
                </div>
                <div class="review-score-pill">
                    ${historicalReceipt ? '本次未结算' : (rep?.totalScore != null ? `${rep.totalScore} 分 · ${escapeHtml(rep.grade)}` : '未结算')}
                </div>
            </div>
            <section class="review-section">
                <h4>诊疗操作与用药监测</h4>
                <div class="review-grid">
                    ${renderDiagnosisReview(historicalReceipt ? null : rep, p)}
                    <div class="review-kv"><strong>治疗转归</strong>${escapeHtml(outcomeText)}</div>
                    ${correctionText ? `<div class="review-kv" style="grid-column:1 / -1;"><strong>末次实际反馈</strong>${escapeHtml(correctionText)}</div>` : ''}
                    <div class="review-kv"><strong>体格检查</strong>${p.hasSeenPhysicalExam ? '已完成' : '未做'}${p.consultCompleted ? ' · 已完成会诊' : ''}</div>
                    <div class="review-kv"><strong>治疗用药</strong>${escapeHtml(drugsList)}</div>
                    <div class="review-kv"><strong>监测 / 仪器</strong>${escapeHtml(devicesList)}</div>
                    <div class="review-kv"><strong>手术记录</strong>${escapeHtml(surgeryList)}</div>
                    <div class="review-kv" style="grid-column:1 / -1;"><strong>检查操作与结果</strong>${escapeHtml(examsList)}</div>
                </div>
            </section>
            ${renderReassessmentResult(p)}
            ${renderWardPlanResult(p)}
            <section class="review-section">
                <h4>${historicalReceipt ? '上次离院加减分明细' : '加减分明细'}</h4>
                ${scoreHtml}
                ${renderMedicationReviewNote(p)}
            </section>
            <section class="review-section">
                <h4>经济情况（小计 <span class="${pNet > 0 ? 'review-pos' : pNet < 0 ? 'review-neg' : ''}">${coinIcon()} ${signedPoints(pNet)}</span>）</h4>
                ${!historicalReceipt && rep?.repeatFinish ? '<p class="doctor-note" style="margin:0 0 6px;">返院重结：仅更新评分，经济与压力不重复计入。</p>' : ''}
                ${ledgerHtml}
            </section>
            <details class="review-chart-wrap" open>
                <summary>完整病历</summary>
                <div id="reviewPatientChart" style="margin-top:8px;"></div>
            </details>`;
    }

    container.innerHTML = `
        <div class="menu-screen review-screen">
            <div class="review-header">
                <h2>本班患者复盘</h2>
                <button type="button" class="btn-secondary" id="btnReviewBack">返回结算</button>
            </div>
            <div class="review-layout">
                <ul class="review-list">${listHtml}</ul>
                <div class="review-detail">${detailHtml}</div>
            </div>
        </div>`;
    if (selected) {
        const chartEl = document.getElementById('reviewPatientChart');
        if (chartEl) renderPatientChart(selected, chartEl);
    }
    container.querySelectorAll('[data-review-uid]').forEach(btn => {
        btn.addEventListener('click', () => {
            gameState.reviewPatientUid = btn.dataset.reviewUid;
            renderShiftReviewScreen(container);
        });
    });
    document.getElementById('btnReviewBack')?.addEventListener('click', () => {
        gameState.screen = gameState.reviewReturnScreen || 'handoff';
        renderScreen();
    });
}
