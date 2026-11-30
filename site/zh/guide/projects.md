# 项目与交换

## 原生项目

原生 Hissabeth JSON 是唯一保留完整项目的格式：序列处方、视场与波长、自定义玻璃、
多重结构、实验台及其元件库引用。

`project_save_as` 写入原生 JSON，并把后续保存链接到该文件。相对路径解析到工作区
项目目录。`project_list` 列出活动文件、已保存项目和最近路径。

## 导入与导出

`project_import` 从原生或 Geopter 项目文本替换当前处方。`project_export` 返回原生或
Geopter JSON 文本。磁盘文件用 `project_open` 打开，新链接项目用 `project_save_as`。

## ZMX

ZMX 交换覆盖 Zemax OpticStudio 序列文件的一个明确子集：

- `UNIT MM`。
- STANDARD、EVENASPH、ODDASPHE、TOROIDAL 和 ZERNFRIN 面型。
- 圆形 CLAP 口径。
- 玻璃库、MODEL 和 MIRROR 玻璃。
- FLD、WAVM、ENPD、FNUM 和 OBNA。
- 对称 VCX/VCY 渐晕。
- TEM 和 PRES。

会改变光学模型但没有原生表示的构造会产生明确错误，绝不会被悄悄丢弃。ZMX 中没有
实验台，因此只能用 ZMX 交换序列部分。

## 单位与约定

序列距离为毫米，波长为纳米，倾角为度。实验台使用台面毫米和角度制旋转。工具模式为
每个字段声明单位；把原生数值传回引擎时不要重复换算。

## 与智能体共享

智能体通过修订感知工具读写同一项目。文件访问范围限制它能触碰的路径。被拒绝的写入
返回稳定错误码和命名字段，而不是写出半个文件。
