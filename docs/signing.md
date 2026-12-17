# 桌面安装包签名

从 0.3.4 起，发布前会逐个验证 13 个安装包的 GitHub Actions 来源签名。Windows 和 macOS 还会检查系统原生签名。临时签名无法建立受操作系统信任的发行者身份。系统可能显示未知发布者或阻止运行。不要把临时证书导入系统信任库。

## 验证下载的安装包

使用支持 `gh attestation` 的 GitHub CLI。将下面的文件名换成下载的 EXE、DMG、DEB 或 RPM 文件名。

```sh
gh attestation verify BitRaster-0.3.4-windows-x64-setup.exe --repo xueweiwujxw/BitRaster --signer-workflow xueweiwujxw/BitRaster/.github/workflows/desktop.yml
```

发布页同时提供 `BitRaster-provenance.jsonl`。下载到同一目录后，可在上面的命令中增加 `--bundle BitRaster-provenance.jsonl` 来读取签名。要限定到某次构建，可再增加 `--source-digest` 和对应的完整 Git 提交 SHA。SHA256SUMS 可用来核对下载内容。

Linux 的 DEB 和 RPM 通过同一份外部签名验证。这里不配置软件源或系统包管理器的信任密钥。

## macOS

默认对应用和只读 DMG 分别进行 ad hoc 签名。验证临时签名可使用 `codesign --verify --strict --verbose=2 文件路径`，查看签名类型可用 `codesign -dv --verbose=2 文件路径`。临时签名没有 Apple 公证票据。

在仓库的 Settings → Secrets and variables → Actions 配置以下 **Secrets**。只在可信设备上导出和编码密钥。不要把私钥、证书密码或 Base64 内容写入仓库、议题或构建日志。

| 名称 | 内容 |
| --- | --- |
| `MACOS_CERTIFICATE_P12` | 一个 Developer ID Application 证书和对应私钥，导出为带密码的 P12，再编码为单行 Base64 |
| `MACOS_CERTIFICATE_PASSWORD` | 导出 P12 时设置的密码 |
| `APPLE_API_KEY_P8` | 有权提交公证的 App Store Connect 团队 API 密钥文件，编码为单行 Base64 |
| `APPLE_API_KEY_ID` | 上述密钥的 Key ID |
| `APPLE_API_ISSUER_ID` | 团队的 Issuer ID |

在同一页面的 **Variables** 中将 `MACOS_SIGNING` 设置为 `developer-id`。限制对 main、发布标签和工作流文件的写入权限。新配置只作用于之后的构建，不会改变之前的发布文件。

Desktop 在 main 和 v 开头标签的 push 构建中使用这些凭据。拉取请求和手动测试构建使用临时签名。启用正式签名后，缺少凭据、证书不唯一、签名失败或公证未通过都会中止构建。保留临时签名时可将变量留空或设为 `adhoc`。

构建在临时钥匙串中导入证书，为应用启用 Hardened Runtime 并签名，再签名压缩的只读 DMG。提交镜像到 Apple，收到 Accepted 后附加并验证公证票据。两个架构的验证结果都记录在 Desktop 构建中。Publish 使用同一提交已测试的镜像，核对摘要后发布。

在 macOS 上验证已公证的 Apple 芯片版镜像，可以运行以下命令。Intel 版请把文件名中的 `arm64` 改为 `x86_64`。

```sh
dmg=BitRaster-0.3.4-macos-arm64.dmg
hdiutil verify "$dmg"
codesign --verify --strict --verbose=2 "$dmg"
xcrun stapler validate "$dmg"
spctl --assess --type open --context context:primary-signature "$dmg"
```

## Windows

公共构建机为每次构建的每个架构生成一个临时的 Authenticode 代码签名证书，私钥不可导出。主程序、安装程序、卸载程序使用同一证书，打包后删除私钥。构建机不会更改根信任库。安装时再次检查签名者和应用内容。用 PowerShell 查看签名时，临时证书会显示信任链警告。

```powershell
Get-AuthenticodeSignature .\BitRaster-0.3.4-windows-x64-setup.exe | Format-List Status, StatusMessage, SignerCertificate
```

在受信任的 Windows 构建机上，`scripts/windows.ps1` 接受可选参数 `-SigningThumbprint`。传入当前用户个人证书存储区中的代码签名证书指纹，私钥需要可用。脚本通过 Windows SDK 的 SignTool 为应用、安装和卸载程序添加 SHA-256 签名与时间戳，并分别验证。此脚本还会执行安装、启动和卸载测试，应使用专用构建环境，避免影响日常安装。

## 参考文档

- [Apple 分发打包](https://developer.apple.com/documentation/xcode/packaging-mac-software-for-distribution)
- [Apple 软件公证](https://developer.apple.com/documentation/security/notarizing-macos-software-before-distribution)
- [Microsoft SignTool](https://learn.microsoft.com/windows/win32/seccrypto/signtool)
- [GitHub 构建来源签名](https://docs.github.com/en/actions/how-tos/secure-your-work/use-artifact-attestations/use-artifact-attestations)
