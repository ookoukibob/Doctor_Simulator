//! History-taking, physical checks, diagnosis and ordinary consultation.
//! Preserve diagnosis-specific doctor activity and first correct diagnosis credit.
use super::*;

pub(super) fn diagnosis(p: &Patient) -> Option<&'static V> {
    p.data()["diagnosisOptions"]
        .as_array()?
        .iter()
        .find(|opt| opt["id"] == p.diagnosis)
}


impl Game {
    pub(super) fn interview(&mut self, i: usize, choices: Vec<String>) -> Result<ClinicalEffect, String> {
        let p = &mut self.patients[i];
        let c = p.data();
        let cost = {
            if !c["interview"].is_object() || p.interviewed || !choices.is_empty() {
                return Err("没有可追加的知情人访谈".into());
            }
            p.interviewed = true;
            5
        };
        Ok(ClinicalEffect::Advance(cost))
    }

    pub(super) fn physical_exam(&mut self, i: usize) -> Result<ClinicalEffect, String> {
        let p = &mut self.patients[i];
        let cost = {
            if p.physical {
                return Err("已经完成查体".into());
            }
            p.physical = true;
            self.physical_count += 1;
            if self.physical_count > self.paid_physicals {
                self.paid_physicals = self.physical_count;
                self.doctor.record(&mut self.coins, self.now, &p.name, "体格检查".into(), 10);
            } else {
                self.emit("change", Some(i), "本次查体奖励已在未完成的班次中领取".into());
            }
            self.doctor.adjust(-1, 0, 0, 0);
            PHYSICAL_EXAM_BASE_MINUTES
        };
        Ok(ClinicalEffect::Advance(cost))
    }

    pub(super) fn confirm_diagnosis(&mut self, i: usize, choices: Vec<String>) -> Result<ClinicalEffect, String> {
        let p = &mut self.patients[i];
        let c = p.data();
        let id = single_choice(&choices)?;
        if p.carried {
            return Err("交接患者已完成首诊，请继续留观复评".into());
        }
        // 诊断更正或返院后再次开具诊断时，先撤销上一笔计分，避免同一患者重复累计。
        match p.current_shift_diagnosis {
            Some(true) => {
                self.stats.correct_diagnoses = (self.stats.correct_diagnoses - 1).max(0)
            }
            Some(false) => {
                self.stats.wrong_diagnoses = (self.stats.wrong_diagnoses - 1).max(0)
            }
            None => {}
        }
        p.clear_feedback(ClinicalFeedbackKind::Diagnosis);
        let changed = p.diagnosis != id;
        p.diagnosis = id.into();
        // 改诊断后清掉尚未结算的旧医嘱；已结算的治疗不撤回。
        if changed && p.outcome != "improved" {
            // A completed device monitoring order is retained, including
            // its extra-order warning. Only an unresolved order is invalidated.
            if p.treatment_tier != "monitoring" {
                p.clear_feedback(ClinicalFeedbackKind::Treatment);
            }
            p.drugs.clear();
            p.devices.clear();
            p.drugs_confirmed = false;
            p.devices_confirmed = false;
        }
        let correct = c["correctDiagnosisId"] == id;
        p.correct = Some(correct);
        p.current_shift_diagnosis = if correct && p.prior_shift_correct_diagnosis {
            None
        } else {
            if correct {
                self.stats.correct_diagnoses += 1;
            } else {
                self.stats.wrong_diagnoses += 1;
            }
            Some(correct)
        };
        if !self.collection.contains(&p.case) {
            self.collection.push(p.case);
        }
        let rewarded = p.diag_rewarded;
        if correct && !rewarded {
            p.diag_rewarded = true;
            let hold = self.stats.correct_treatments == 0 && self.stats.successful_surgeries == 0;
            self.doctor.add_diagnosis_income(&mut self.coins, self.now, &p.name, "诊断准确".into(), 15, false, hold);
            self.streak_hit(i, true);
        } else if !correct {
            self.diag_streak = 0;
            let evidence = p.physical || p.exams.iter().any(|e| {
                e["id"].as_str().is_some_and(|id| is_recommended_exam(c, id))
            });
            let clue = if evidence {
                "诊断存疑 · 与当前查体或已回报检查线索存在出入，可对照通俗解读重新核对。"
            } else {
                "诊断存疑 · 客观依据尚不足，建议先开具关键辅助检查后再判断。"
            };
            self.corrective(i, ClinicalFeedbackKind::Diagnosis, clue.into());
        }
        self.advance_for(5, if correct && rewarded {
            doctor::Activity::Reconfirm
        } else {
            doctor::Activity::Diagnosis { correct }
        });
        Ok(ClinicalEffect::Immediate)
    }

    pub(super) fn ordinary_consult(&mut self, i: usize, choices: Vec<String>) -> Result<ClinicalEffect, String> {
        let night = self.level % 2 == 0;
        let p = &mut self.patients[i];
        let c = p.data();
        let cost = {
            if p.consulted {
                return Err("本次接诊已完成会诊".into());
            }
            let dept = single_choice(&choices)?;
            let target = &diagnosis(p).ok_or("请先给出诊断")?["primaryDept"];
            if *target == self.department || dept == self.department {
                return Err("本科无需会诊".into());
            }
            let d = departments()
                .iter()
                .find(|d| d["id"] == dept)
                .ok_or("没有该会诊科室")?;
            if p.correct == Some(true)
                && c["correctDiagnosisId"] == p.diagnosis
                && *target == dept
            {
                self.stats.consults += 1;
                p.consulted = true;
                p.clear_feedback(ClinicalFeedbackKind::Consult);
                if p.critical && !p.stabilized {
                    self.stats.stabilized += 1;
                }
                p.stabilized = true;
                p.countdown = 0;
                self.emit(
                    "change",
                    Some(i),
                    format!("会诊成功 · {}", d["name"].as_str().unwrap_or(dept)),
                );
            } else {
                self.stats.wrong_treatments += 1;
                self.corrective(i, ClinicalFeedbackKind::Consult, "该科室无法处理此问题".into());
            }
            if night {
                25
            } else {
                20
            }
        };
        Ok(ClinicalEffect::Advance(cost))
    }

}
