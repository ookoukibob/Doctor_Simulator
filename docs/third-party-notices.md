# 第三方许可声明

仓库的 [MIT 许可证](../LICENSE) 适用于版权持有人有权授权的现行项目自有代码及相关文档。独立第三方数据、依赖、素材及其原有版权、归属和许可声明不因该许可证而改变；历史归档保留其原有声明。使用、修改或转发第三方材料时，仍须遵循各自许可。

## 病例数据来源及改编说明

部分模拟病例改编自下列数据集。项目对内容进行了中文改写或转换为游戏病例结构；这些内容不是原始真实病历，来源信息保留在病例记录中。以下署名和许可证保留原数据的归属，不代表原作者认可本游戏或其模拟结论。

### MentalBench

- 来源：[MentalBench（hysong）](https://huggingface.co/datasets/hysong/MentalBench)
- 署名：Hoyun Song 等。相关[论文](https://arxiv.org/abs/2602.12871)作者为 Hoyun Song、Migyeong Kang、Jisu Shin、Jihyun Kim、Chanbi Park、Hangyeol Yoo、Jihyun An、Alice Oh、Jinyoung Han、KyungTae Lim。
- 原数据许可：[CC BY 4.0（署名 4.0 国际）](https://creativecommons.org/licenses/by/4.0/)，[法律文本](https://creativecommons.org/licenses/by/4.0/legalcode)。

### CMB（Chinese Medical Benchmark）

- 来源：[FreedomIntelligence/CMB](https://github.com/FreedomIntelligence/CMB)
- 署名：FreedomIntelligence 项目团队；参见 [CMB 论文](https://arxiv.org/abs/2308.08833)及原项目的 Citation 说明。
- 原数据许可：[Apache License 2.0](https://www.apache.org/licenses/LICENSE-2.0)。[完整许可副本](licenses/Apache-2.0.txt)

### medical-o1-reasoning-SFT

- 来源：[FreedomIntelligence/medical-o1-reasoning-SFT](https://huggingface.co/datasets/FreedomIntelligence/medical-o1-reasoning-SFT)
- 署名：FreedomIntelligence；相关[论文](https://arxiv.org/abs/2412.18925)作者为 Junying Chen、Zhenyang Cai、Ke Ji、Xidong Wang、Wanlong Liu、Rongsheng Wang、Jianye Hou、Benyou Wang。
- 原数据许可：[Apache License 2.0](https://www.apache.org/licenses/LICENSE-2.0)。[完整许可副本](licenses/Apache-2.0.txt)

上述第三方数据集继续适用各自的许可协议。

## 其他第三方材料

Rust 和 JavaScript 第三方依赖及独立素材适用其随附或声明的许可证。保留原始版权与许可通知，依赖版本及许可记录见相应的依赖清单和锁文件。旧版压缩归档中的历史声明不因现行项目采用 MIT 而被删除或替换。

## Clinic in Session 桌面病例补丁

现役桌面数据库的九个病例补丁同步自 [Antaresvy/clinic-in-session 973cd13100ae](https://github.com/Antaresvy/clinic-in-session/tree/973cd13100aed87dc584815fe8a2a568e3a67dec)，共同基线及内容哈希见 [同步记录](clinic-upstream-sync.md)。保留上游 [MIT 许可与 TianxiaOMO 版权声明](https://github.com/Antaresvy/clinic-in-session/blob/973cd13100aed87dc584815fe8a2a568e3a67dec/LICENSE)；原第三方病例来源及许可不因本次同步改变。
