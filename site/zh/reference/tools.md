# 工具目录

应用内助手、MCP 服务器和批处理脚本使用同一套工具。`capabilities` 返回的模式是权威
定义；本页按用途分组。

`读` 工具不改变项目。`写` 工具需要当前修订；支持预览的工具还需要 `apply: true`
才会提交。

## 工作区与历史

| 工具                            | 访问 | 用途                                   |
| ------------------------------- | ---- | -------------------------------------- |
| `workspace_status`              | 读   | 工作区状态、恢复状态、活动文件和修订。 |
| `workspace_retry`               | 写   | 恢复期间重新读取用户修复后的文件。     |
| `workspace_recover`             | 写   | 验证替换项目或新建系统。               |
| `history_list`                  | 读   | 修订快照与撤销/重做可用性。            |
| `history_undo` / `history_redo` | 写   | 在工作区历史中前后移动。               |
| `history_restore`               | 写   | 按索引恢复快照。                       |
| `history_compare`               | 读   | 指标增量与逐面处方差异。               |
| `capabilities`                  | 读   | 已实现工具、单位、后端和物理范围。     |

## 处方

| 工具                     | 访问 | 用途                                       |
| ------------------------ | ---- | ------------------------------------------ |
| `system_get`             | 读   | 完整处方和修订。                           |
| `system_set`             | 写   | 原子保存完整处方。                         |
| `system_validate`        | 读   | 验证处方而不改变工作区。                   |
| `system_resolved`        | 读   | 应用活动结构后的处方。                     |
| `configuration_activate` | 写   | 选择多重结构索引。                         |
| `surface_edit`           | 读   | 在草稿中增删面行。                         |
| `design_summary`         | 读   | 一阶参数、RMS 光斑、畸变、色差和厚度摘要。 |
| `prescription_report`    | 读   | 结构化表格与规范文本。                     |
| `paraxial`               | 读   | 一阶矩阵、焦距、共轭和光瞳。               |
| `paraxial_trace`         | 读   | 逐顶点轴向和主光线表。                     |
| `trace_inspect`          | 读   | 单条光瞳或有限光源光线及失败原因。         |
| `trace_ray`              | 读   | 在已存或任意视场追迹光瞳光线。             |
| `layout`                 | 读   | 已存视场的全局三维光路。                   |
| `surface_sag`            | 读   | 径向矢高及其导数。                         |

## 几何与材料

| 工具              | 访问 | 用途                                  |
| ----------------- | ---- | ------------------------------------- |
| `materials_list`  | 读   | 合格玻璃键。                          |
| `catalog_list`    | 读   | 厂商玻璃库安装状态与链接。            |
| `material_search` | 读   | 玻璃库元数据搜索。                    |
| `material_index`  | 读   | 带环境修正的指定波长折射率。          |
| `air_index`       | 读   | 绝对空气折射率。                      |
| `catalog_import`  | 写   | 用 AGF 文本替换指定名称的项目玻璃库。 |

## 分析

| 工具                      | 访问 | 用途                                          |
| ------------------------- | ---- | --------------------------------------------- |
| `spot_diagram`            | 读   | 网格或六边形光瞳点列图，含 RMS 和被拒光线数。 |
| `polychromatic_spot`      | 读   | 按光谱和面积加权的点列图。                    |
| `geometric_mtf`           | 读   | 物理频率网格上的几何 OTF/MTF。                |
| `ray_fan`                 | 读   | 子午和弧矢光线曲线。                          |
| `opd_fan`                 | 读   | 以波为单位的 OPD 曲线。                       |
| `longitudinal_aberration` | 读   | 轴向球差随光瞳半径变化。                      |
| `spherochromatism`        | 读   | 各波长球差。                                  |
| `astigmatism`             | 读   | 弧矢与子午焦点分离。                          |
| `distortion`              | 读   | 像面主光线畸变。                              |
| `field_curvature`         | 读   | 连续径向视场扫描。                            |
| `wavefront`               | 读   | 带掩模的光瞳波前、RMS 和 PV。                 |
| `wavefront_zernike`       | 读   | Noll Zernike 分解。                           |
| `diffraction_psf`         | 读   | FFT PSF 与采样斯特列尔比。                    |
| `diffraction_mtf`         | 读   | FFT 路径的衍射 MTF。                          |
| `huygens_psf`             | 读   | 直接惠更斯-菲涅耳 PSF。                       |
| `huygens_mtf`             | 读   | 由惠更斯 PSF 得到的 MTF。                     |
| `encircled_energy`        | 读   | 几何包围能量。                                |
| `gaussian_beam`           | 读   | 近轴高斯光束传播。                            |
| `gaussian_sweep`          | 读   | 跨波长的高斯光束、耦合与狭缝扫描。             |
| `fiber_coupling`          | 读   | 高斯重叠耦合效率。                            |
| `chromatic_focus`         | 读   | 波长区间内的近轴焦点偏移。                    |
| `aperture_report`         | 读   | 参考波长的绘图包络。                          |

## 优化与公差

| 工具                    | 访问 | 用途                                     |
| ----------------------- | ---- | ---------------------------------------- |
| `optimize`              | 写   | DLS 优化；除非 `apply`，否则只预览。     |
| `tolerance_sensitivity` | 读   | 正负灵敏度、RSS 估计，可选自动对焦。     |
| `tolerance_monte_carlo` | 读   | 带种子的并行试验、百分位、良率和直方图。 |
| `autofocus`             | 写   | 把最终像距设为近轴焦点。                 |
| `solve`                 | 写   | 保存间隔约束并重算约束。                 |
| `solve_recalculate`     | 写   | 重新计算所有已保存间隔约束。             |
| `vignetting_update`     | 写   | 计算并保存方向渐晕因子。                 |

## 项目

| 工具              | 访问 | 用途                             |
| ----------------- | ---- | -------------------------------- |
| `project_list`    | 读   | 活动文件、已保存项目和最近路径。 |
| `project_open`    | 写   | 打开并链接原生或 ZMX 文件。      |
| `project_save_as` | 写   | 保存原生 JSON 并链接后续保存。   |
| `project_new`     | 写   | 用空白处方替换项目。             |
| `project_import`  | 写   | 从原生或 Geopter 文本替换处方。  |
| `project_export`  | 读   | 导出原生或 Geopter JSON 文本。   |

## 激光实验台

| 工具                     | 访问 | 用途                             |
| ------------------------ | ---- | -------------------------------- |
| `bench_get`              | 读   | 已保存实验台和修订。             |
| `bench_example`          | 读   | 只读双臂示例。                   |
| `bench_set`              | 写   | 在当前修订保存实验台。           |
| `bench_trace`            | 读   | 追迹已保存或草稿实验台，不写入。 |
| `bench_assembly`         | 读   | 装配坐标、镜架、物料清单和间隙。 |
| `bench_catalog`          | 读   | 实验室光学件和安装组件。         |
| `bench_template`         | 写   | 预览或保存安装好的实验台模板。   |
| `bench_auto_aim`         | 写   | 求解旋转和发射方向。             |
| `bench_solve_lens`       | 写   | 沿入射光轴求解透镜或曲面镜位置。 |
| `bench_wavelength_sweep` | 读   | 逐波长的光斑、走离与透过率扫描。 |
| `bench_lab_check`        | 读   | 位移台、支路路径、断言和诊断。   |
| `bench_drawing`          | 读   | 共享俯视图。                     |
| `bench_field`            | 读   | 支路或端口的复场。               |
| `bench_readout`          | 读   | 探测器的模态相机读出。           |
| `bench_network`          | 读   | 单一波长的复传输矩阵。           |
| `bench_alignment_guide`  | 读   | 安装步骤与对准估计。             |
| `bench_export_blueprint` | 读   | 蓝图、SOP、PNG 或三维布局。      |
| `result_freshness`       | 读   | 实验台报告是否仍与项目一致。     |

## 批处理与交付物

| 工具              | 访问 | 用途                           |
| ----------------- | ---- | ------------------------------ |
| `batch`           | 写   | 一次锁内的有序命令，支持回滚。 |
| `artifact_start`  | 读   | 启动后台交付物。               |
| `artifact_status` | 读   | 轮询交付物作业。               |
| `artifact_fetch`  | 读   | 获取完成的字节。               |
| `artifact_export` | 写   | 把完成的交付物写到范围内路径。 |
| `artifact_cancel` | 读   | 取消排队或运行中的作业。       |
