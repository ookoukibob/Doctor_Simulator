//! Admission, expedited bed release and transfer-out commands.
//! Actual bed allocation is delegated to the established placement module.
use super::*;

impl Game {
    pub(super) fn admit_patient(&mut self, i: usize, kind: &str, choices: Vec<String>) -> Result<ClinicalEffect, String> {
        let p = &mut self.patients[i];
        let cost = {
            if !p.slot.starts_with("op-") {
                return Err("患者已在病房".into());
            }
            let slot = match (kind, self.free_slot(true, false)) {
                ("admit", Some(s)) => s,
                ("expedite", None) => {
                    let j = single_choice(&choices)?.parse::<usize>().map_err(|_| "请选择患者")?;
                    let target = self
                        .patients
                        .get(j)
                        .filter(|p| {
                            p.status == "active"
                                && p.slot.starts_with("wd-")
                                && p.surgery_until == 0
                                && p.ward_plan_due_at == 0
                        })
                        .ok_or("无法为此患者办理出院")?;
                    let s = target.slot.clone();
                    self.discharge(j, false);
                    s
                }
                ("admit", None) => return Err("病房已满，请申请转科或加急腾床".into()),
                _ => return Err("病房尚有空床".into()),
            };
            let p = &mut self.patients[i];
            p.slot = slot;
            p.needs_admission = true;
            p.admitted = true;
            self.emit("admit", Some(i), "已收治入院".into());
            15
        };
        Ok(ClinicalEffect::Advance(cost))
    }

    pub(super) fn transfer_patient(&mut self, i: usize) -> Result<ClinicalEffect, String> {
        let p = &mut self.patients[i];
        let cost = {
            p.status = "transferred_out".into();
            p.slot.clear();
            self.emit("followup", Some(i), "已申请转科".into());
            15
        };
        Ok(ClinicalEffect::Advance(cost))
    }

}
