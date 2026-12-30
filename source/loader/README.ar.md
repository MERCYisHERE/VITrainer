<div align="center">

<img alt="VISE — VI Script Extender" src="docs/assets/banner.jpg" width="100%">

<br/>

[![Latest Release](https://img.shields.io/github/v/release/letilav0/VISE?style=flat-square&label=Download&color=ec4899)](https://github.com/letilav0/VISE/releases/latest)
[![Fluxer Community](https://img.shields.io/badge/Fluxer-Join%20Community-5865F2?style=flat-square)](https://fluxer.gg/qVj9nZUv)
[![Windows + Linux CI](https://img.shields.io/github/actions/workflow/status/letilav0/VISE/offline-smoke.yml?branch=main&style=flat-square&label=CI&logo=githubactions&logoColor=white)](https://github.com/letilav0/VISE/actions/workflows/offline-smoke.yml)
[![Natives](https://img.shields.io/badge/1.0.2.1%20Natives-6%2C829%2F6%2C829%20Verified-f59e0b?style=flat-square)](https://letilav0.github.io/VISE/)
[![C ABI](https://img.shields.io/badge/C%2FC%2B%2B%20SDK-ABI%201.11-06b6d4?style=flat-square)](docs/abi.md)
[![Platforms](https://img.shields.io/badge/Windows%20%7C%20Linux-45%2B%20Runners%20%C2%B7%208%20Launchers-6366f1?style=flat-square)](#التثبيت)
[![License](https://img.shields.io/github/license/letilav0/VISE?style=flat-square&color=10b981)](LICENSE)

<br/>

[English](README.md) | [Русский](README.ru.md) | [Türkçe](README.tr.md) | [한국어](README.ko.md) | **العربية**

<br/>

[التثبيت](#التثبيت) · [معاينة القائمة](#معاينة-القائمة) · [التحكم](#التحكم) · [تثبيت التعديلات](#تثبيت-التعديلات) · [تطوير تعديل](#تطوير-تعديل) · [مجتمع Fluxer](https://fluxer.gg/qVj9nZUv) · [فهرس دوال اللعبة](https://letilav0.github.io/VISE/) · [سجل التغييرات](CHANGELOG.md) · [نظرة تقنية](#نظرة-تقنية)

</div>

<div dir="rtl">

---

**VISE** اختصار لـ **VI Script Extender**. يتيح لك تثبيت التعديلات وكتابة السكربتات واستخدام قائمة التحكم المدمجة `vise-menu.asi` في طور اللعب الفردي دون اتصال في **GTA VI**، إصدار `1.0.2.1`. المشروع مفتوح المصدر ويدعم إعادة تحميل سكربتات Luau أثناء اللعب، وإضافات C وC++ بصيغتي `.asi` و`.so`، وتعديلات ViceHook وScriptHook-VI.

تعمل الحزمة مع مشغلات مثل VODKA وLarpCity وCNF-Larp وDILIH وJaxe وSousa وLARPSLOP وReVIctory وVesper وVIctory، ومع PengVIn وxmem على لينكس. يمكنك تثبيتها بجانب المشغّل دون تعديل ملف اللعبة التنفيذي. تجد الإصدارات الجديدة ونقاشات البرمجة والمساعدة في [مجتمع VISE على Fluxer](https://fluxer.gg/qVj9nZUv).

## التثبيت

### ويندوز

يتعرف المثبّت أيضًا على Aura وVODKA RDNA وTequila وLarp-AMD وMiniXS وGIMZZY وFoxhound وDarner وOceanDrive وAnachronic وDarlingLucia وJustCity وClancy وKestrel-Next وProject ReVIve.

في **VODKA 0.7.0** والإصدارات الأحدث، افتح **Mods → VISE** لإدارة الإضافات والسكربتات. يتيح تبويب **Mods** في **Ignition 1.3.11** تثبيت VISE وتحديثه مباشرة.

**للتثبيت اليدوي**

1. نزّل `VISE-Runner-Bundle-*-windows-x64.zip` من [صفحة الإصدارات](https://github.com/letilav0/VISE/releases/latest). تضم الحزمة النواة والقائمة ودعم الفأرة ولوحة المفاتيح وVFS والخامات ومحمّل Luau والتوافق مع ViceHook وScriptHook-VI.
2. فك ضغط الأرشيف كاملًا وشغّل `Install-VISE.cmd`. اختر مجلد المشغّل الذي يحتوي على الملف التنفيذي. إذا وجدت ملفات بيانات اللعبة فقط، ارجع إلى المجلد الذي تشغّل اللعبة منه. يحتفظ المثبّت بنسخة من `xinput1_4.dll` الموجود ويحافظ على `vise.ini` وإعدادات الإضافات وتعديلاتك الخاصة.
3. اختر **VISE Menu** بالأسهم لتثبيت القائمة. تتوفر أيضًا خيارات **Kerosene + VISE Menu** و**Kerosene only** و**None**. يستخدم المثبّت النسخة المرفقة في `optional/kerosene.zip` عند اختيار Kerosene.
4. شغّل اللعبة كالمعتاد وانتظر اكتمال تجميع المظللات. افتح القائمة بمفتاح **Insert**. قد يبقى **F4** مخصصًا لها إذا حدّثت تثبيتًا سابقًا.

### تفعيل العربية

في نسخة تضم دعم العربية، افتح **Settings → Language** واختر **العربية**. إن لم يظهر الخيار، تأكد من وجود [ملف الترجمة](plugins/vise-menu/locales/ar.json) في `plugins/locales/ar.json` ثم اختر **Reload Locale Files**. استخدم إصدار القائمة المرفق مع الترجمة حتى تتصل الحروف وتظهر الكلمات بالترتيب الصحيح. تعتمد معالجة النص على مكتبة ICU في ويندوز. إذا غابت المكتبة، كما قد يحدث في بعض إصدارات Wine القديمة، فقد تظهر الحروف منفصلة أو بترتيب خاطئ. قد تبقى بعض الأوصاف بالإنجليزية.

### أين أضع الملفات؟

يتعرف المثبّت على VODKA Launcher وTequila Launcher وAmericasLauncher وIgnition وXSEmu وVILauncher وViceLauncher وMiniXS Launcher وLARP Launcher. يمكنه العثور على مشغّل تغير اسمه إذا كان الملف التنفيذي الوحيد المؤهل في مجلد بناء AmericasLauncher أو مجلد `bin` يحمل علامات المشغّل.

| المشغّل | موقع التثبيت |
| --- | --- |
| **VODKA / VODKA Launcher** | بجانب `vodka.exe`. يتعرف عليه المثبّت تلقائيًا. |
| **Tequila / Tequila Launcher** | بجانب `tequila.exe` و`tequila-launcher.exe` خارج مجلد `native`. |
| **Aura** | بجانب `aura.exe` في `AURA\engine\` للإصدار 1.1.0. |
| **LarpCity / CNF-Larp / Larp** | بجانب `larp.exe`، غالبًا في `Larp\bin\`. |
| **DILIH / Jaxe / Sousa / MiniXS** | المجلد الذي يحتوي على ملف التشغيل، مثل `bin\`. |
| **AmericasLauncher** | بجانب المشغّل المثبّت أو المبني في `%LOCALAPPDATA%\AmericasLauncher\sources\<runner>\` أو المسار الذي خصصته. |
| **LARPSLOP** | بجانب `larp.exe` في `LARPSLOP\`. |
| **ReVIctory / VIctory** | بجانب `revictory.exe` أو `victory.exe`. |
| **Vesper** | بجانب `vesper.exe` في `vesper\`. |
| **Coroq 1.5.1 فأحدث / Kelvaroq** | فك ضغط `VISE-Kelvaroq-*-windows-x64.zip` في مجلد مستقل. أضف `vise_kelvaroq_hook.dll` من **Mods → Add a mod...** في Coroq أو **Mods → Add a script hook** في Kelvaroq. يتجاهل هذا الوضع `xinput1_4.dll`. راجع [دليل التكامل](docs/kelvaroq.md). |
| **PengVIn / xmem / Vesper على لينكس** | استخدم `./Install-VISE.sh` حسب طريقة التشغيل أدناه. |

عند التثبيت المعتاد في ويندوز، ستجد بجانب المشغّل ملفات `xinput1_4.dll` و`vise_core.dll` و`vise.ini` ومجلدات `profiles/` و`plugins/` و`scripts/`. يدعم سطر الأوامر `Install-VISE.cmd /install "<dir>"` و`Install-VISE.cmd /uninstall "<dir>"`. استخدم `--no-trainer` لتخطي القائمة. تتوفر أدوات التطوير ومضيفات الاختبار ضمن حزم المطوّرين في صفحة الإصدارات.

يضبط المثبّت `reload_key=145` في `ViceHook.ini` ليستخدم إعادة التحميل مفتاح **Scroll Lock**، وتبقى **F4** لـ Kerosene و**Insert** لـ VISE. في الإعدادات الجديدة تكون القيم `enable_overlay = true` و`game_tick = frame` و`max_scripts = 64`، والأخيرة ضمن قسم `[luau]`.

**تجنب تعارض المحمّلات.** أبقِ نسخة VISE من `xinput1_4.dll` بجانب المشغّل. قد يستبدلها محمّل آخر يحمل الاسم نفسه. يتحكم خيار **Native mods** في [VODKA](https://github.com/skuza-oss/vodka/blob/v0.7.0/README.md#mods) بمحمّل `mods/` المنفصل.

> **للتحقق من نجاح التثبيت** افتح `vise.log` بجانب المشغّل بعد التشغيل الأول. ابحث عن `matched target image: build='1.0.2.1'` وعن `loaded plugin 'vise-menu.asi'` إذا اخترت القائمة.

### لينكس مع PengVIn أو xmem أو Vesper

1. اختر من [الإصدارات](https://github.com/letilav0/VISE/releases/latest) حزمة ويندوز لتشغيل PengVIn عبر Proton أو Wine مع واجهة DX12. للتشغيل الأصلي بصيغة ELF استخدم `VISE-Linux-Runner-Bundle-*-linux-x64.tar.gz`. فك الضغط ثم شغّل المثبّت. يمكنك حذف المسار ليبحث عن المشغّل تلقائيًا.
2. شغّل الأمر المناسب لبيئتك بعد استبدال المسار بمسار المشغّل لديك.

<div dir="ltr">

```bash
./Install-VISE.sh --install /path/to/runner
```

</div>

<div dir="ltr">

```bash
# PengVIn (Proton / Wine run.sh):
cd ~/Games/PengVIn && ./run.sh play 'WINEDLLOVERRIDES=mmdevapi=b;d3dcompiler_47=n,b;xinput1_4=n,b;winemenubuilder.exe=d'

# Native Linux ELF (PengVIn native / xmem):
cd /path/to/native-runner && LD_PRELOAD="$PWD/libvise_core.so" ./xmem
```

</div>

راجع [دليل لينكس](docs/linux-runner-guide.md) لإعداد PengVIn وخيارات SteamOS وحل مشكلات التشغيل.

## التحكم

| الإجراء | لوحة المفاتيح | يد Xbox أو PlayStation DualSense |
| --- | --- | --- |
| فتح القائمة وإغلاقها | `Insert` أو `F4` في بعض الترقيات | `LB / L1 + D-Pad Right` أو `RB + D-Pad Left`، ويمكن تخصيصها |
| [مركز التعديلات المشترك](docs/ui/kit.md#one-mods-menu-for-every-mod) | `F7` افتراضيًا | `LB + RB` أو `L1 + R1` |
| وحدة أوامر اللعبة | `~` بعد تفعيل `vise-console.asi` | — |
| التنقل | الأسهم أو `Numpad 8 / 2 / 4 / 6` | أزرار الاتجاهات أو العصا اليسرى |
| اختيار أو تبديل | `Enter` أو `Numpad 5` | `A` أو زر التقاطع |
| رجوع | `Backspace` أو `Numpad 0` | `B` أو الدائرة |
| التنقل السريع | `PageUp` و`PageDown` و`Home` و`End` | — |
| المفضلة أو الإجراء الثانوي | `F7` أو `Numpad *` | `X` أو المربع |
| الاختصارات السريعة | فعّلها من **Settings → Quick Hotkeys** للكاميرا الحرة وتجاوز العوائق ومنظور الشخص الأول والانتقال للعلامة والعلاج والإصلاح | — |
| تثبيت توجيه الفأرة عبر `vise-mnk.asi` | `F2`، والزر الأيسر للإطلاق أو التسارع والأيمن للتصويب أو الفرملة. يطابق `X` زر Xbox في أحداث الضغط السريع | تنتقل الأولوية تلقائيًا إلى يد التحكم |

تنتظر الإضافة تلقائيًا عند توفر دعم أصلي للفأرة ولوحة المفاتيح. يشرح [دليل التحكم على الحاسوب](docs/mnk-controls.md) ضبط حساسية التصويب وملف `plugins/vise-mnk.ini`.

## تثبيت التعديلات

- **إضافات C وC++** ضع ملفات `.asi` في ويندوز أو `.so` في لينكس داخل `plugins/`. يمكن وضع إضافات ASI العادية هناك أيضًا. يبقيها VISE محملة دون استدعاء واجهة SDK الخاصة به.
- **سكربتات Luau** ضع ملفات `.luau` في `scripts/`. يعيد VISE تحميلها عند تعديلها أثناء اللعب.
- **استبدال ملفات البيانات** تحافظ إضافة `vise-vfs.asi` على مسار الملف داخل `mods/<mount>/<path>`. مثلًا، يحل `mods/common/data/handling.meta` محل `common:/data/handling.meta`. ينطبق ذلك أيضًا على `platform` و`g` وملفات `.xml` و`.ymt` و`.rpf`.
- **الأصول الإضافية** ضع ملفات RAGE9 مثل `.zft` و`.zdr` و`.ztd` و`.zcd` و`.zdd` و`.zbn` و`.zmap` و`.ztyp` و`.zmt` في `mods/stream/` أو مجلداته الفرعية. يشرح [دليل VFS](docs/vfs-modding-guide.md) تسجيل أصول جديدة دون نسخ أرشيف كامل.
- **الخامات** أنشئ ملف `.dgtex` من صورة PNG وقالب أصلي باستخدام `scripts/stream-texture/stream_texture.py` ثم ضعه في `mods/textures/`. اربطه بمواضع النموذج المنسوخ عبر `stream_texture.py slot`. راجع [الخامات المخصصة](docs/custom-textures.md).
- **الأسلحة** تتيح `vise.weapon.register` تسجيل سلاح بهوية واسم وأيقونة مخصصة من قالب أصلي. راجع [الأسلحة المخصصة](docs/custom-weapons.md).
- **التعطيل المؤقت** انقل الملف إلى `plugins/disabled/` أو `scripts/disabled/`. يمكنك أيضًا تبديل حالة السكربتات وإعادة توجيه VFS من داخل القائمة.

## معاينة القائمة

بُنيت `plugins/vise-menu.asi` باستخدام حزمة التطوير العامة للمشروع. تستورد النسخة الرسمية من القائمة دوالها الثابتة من `KERNEL32.dll`. يمكنك الاختيار بين خمسة مظاهر واثنتي عشرة لغة، وإدارة سكربتات Luau من داخل اللعبة.

- **المركبات** تضم القائمة 402 خيارًا في 25 فئة، منها 329 موديلًا أساسيًا و73 نسخة للشرطة والخدمات والجيش. استدعِ مركبة باسمها أو بقيمة `0xHash`، وعدّل قيادتها وتعليقها وطلاءها وقطعها. يتيح **قراجي** حفظ المركبة مع برست المصنع وطقمها واستعادتها.
- **الشخصيات** اختر من بين 2319 نموذجًا و6311 قطعة ملابس، وثبّت خانات محددة عند اختيار زي عشوائي. تتوفر تحذيرات للحفظ و742 سيناريو وخيارات التدريب واللياقة والتركيز والمطاردة والعلاقة بين جيسون ولوسيا.
- **العالم والمهام** تصفح 2757 موقعًا ومتجرًا و220 مهمة مسماة ضمن 266 عقدة قصة و105 مراحل سكربت. تتوفر كاميرا حرة ووضع تصوير و117 سلاحًا ومجموعات مجسمات محفوظة و17 أداة للتجربة.
- **التحكم والأداء** تشمل القائمة إشارات أزرار DualSense، وقياس أداء الإضافات، وإدارة المحفظة والبنك والمخبأ والتحويلات.

<table>
  <tr>
    <td align="center" width="49%">
      <img src="docs/assets/vise-menu-preview.png" alt="VISE Menu — Classic Blue Theme" width="100%">
      <br/>
      <sub><strong>Classic Blue</strong> — الألوان الافتراضية ولوحة البيانات</sub>
    </td>
    <td align="center" width="49%">
      <img src="docs/assets/vise-menu-vicedusk.png" alt="VISE Menu — Vice Dusk Theme" width="100%">
      <br/>
      <sub><strong>Vice Dusk</strong> — ألوان الغروب ولوحة البيانات</sub>
    </td>
  </tr>
</table>

## نظرة تقنية

يعمل VISE بنواة صغيرة هي `vise_core.dll` في ويندوز و`libvise_core.so` في لينكس. يتيح المشروع تطوير إضافات بلغة C11 أو C++20 وكتابة سكربتات Luau في بيئة معزولة. تتوسع الواجهة الثنائية بإضافة حقول جديدة في نهايتها للحفاظ على التوافق مع الإضافات السابقة. يحدد [ملف الواجهة](sdk/include/vise.h) الإصدار الحالي.

| المكوّن | ما يقدمه |
| --- | --- |
| حزمة التطوير والدوال | توفر واجهة C وطبقة C++ و[واجهة رسم](docs/ui/c-abi.md) لقراءة السجل عبر `read_log`، وتسجيل معالجات الدوال وإلغائها، والتعامل مع الأحداث ولوحة المفاتيح والرسم. |
| التشخيص أثناء اللعب | تعرض [وحدة الأوامر](docs/native-console.md) سجل `vise.log` وتكمل أسماء الدوال عند ضغط Tab. يتتبع [مسجّل الاستدعاءات](docs/native-tracer.md) الدوال ويصدّر نتائج بصيغة JSONL. |
| توافق الإضافات | يدعم [ViceHook وScriptHook-VI](docs/compat-layer.md) الإضافات القائمة والخامات في DX12 والتعايش مع محمّل ViceHook خارجي. |
| Luau | يعزل المحمّل أخطاء السكربتات ويدعم `game_tick = frame` و`require()` والتخزين والأحداث. تتيح أدوات الاختبار تشغيل السكربتات في بيئة تحاكي اللعبة. |
| واجهة اللعبة | يمكن عرض إشعارات وتلميحات وإضافة صفوف إلى الإعدادات والتعامل مع [شاشة الهاتف](docs/ui/phone.md) و[الخريطة](docs/ui/map.md) و[الراديو](docs/ui/radio.md) والنصوص الديناميكية عبر `text_set` و`text_clear`. |
| الملفات والبث | يبدأ `vise-vfs.asi` مبكرًا لقراءة الملفات البديلة من `mods/<mount>/<path>` وتسجيل ملفات `mods/stream/` والمحتوى الإضافي. |
| الخامات | يتيح `vise-textures.asi` إضافة خامات `.dgtex` أو استبدالها عند القراءة عبر DirectStorage مع إبقاء ملفات اللعبة الأصلية كما هي. |
| العرض والإدخال | يستخدم ويندوز `xinput1_4.dll` وواجهة ImGui فوق DX12. يستخدم لينكس `LD_PRELOAD` مع دعم الإشارات في POSIX. |
| التحقق | يعرض [جدول اختبارات التشغيل](docs/live-verification.md) المشغلات التي اختبرها المشروع والإصدارات التي تغطيها النتائج. |

<details>
<summary><strong>حالة المكوّنات ومخطط البنية</strong></summary>

### حالة التنفيذ

يلخص الجدول نطاق التحقق الموثق في المشروع. تختلف تغطية الاختبارات باختلاف المنصة والإصدار.

| المكوّن | نوع التحقق | النطاق |
| --- | --- | --- |
| واجهة C11 وحزمة C++20 | اختبارات التوافق والتشغيل | تخطيط هياكل x64 وقواعد توافق الإصدارات واستدعاءات المضيف. |
| نواة ويندوز | داخل اللعبة | تشغيل السكربتات والتحقق من 6829 دالة والرسم عبر DX12. |
| نواة لينكس وLuau | التكامل المستمر على Ubuntu | بناء ELF64 مع `-Werror` وفحص الرموز المصدّرة وتشغيل الاختبارات المحلية. |
| ViceHook وSHVI | اختبارات التوافق | تحميل الإضافات والتعامل مع الاعتماديات والمحمّلات الخارجية. |
| ملفات تعريف اللعبة ووثائق المحرك | تدقيق 6829 من 6829 دالة | 58 نطاق أسماء ومقارنة 1051 فرقًا في الواجهة مع فهرس ragetools. |
| القائمة ووحدة الأوامر | البناء والاختبارات | المركبات والأسلحة والمهام والتصوير والقوائم والتشخيص. |
| Luau وأدوات التعديلات | التحقق الصارم واختبارات المضيف | إعادة التحميل وعزل الأخطاء وتجارب واجهات اللعبة دون تشغيلها. |
| أدوات الإدارة والأمثلة وبوابة المطورين | التكامل المستمر | التثبيت والتشخيص وإنشاء المشاريع والتحقق من الحزم والوثائق. |

### بنية المشروع

<div dir="ltr">

```mermaid
flowchart LR
    subgraph WinLive["Windows x64 Runtime (Verified Live on 1.0.2.1)"]
        WinRunner["Windows Runner (45+ Forks / 8 Launchers)"] --> Proxy["xinput1_4.dll Proxy"]
        Proxy --> CoreDLL["vise_core.dll + SEH Guard + Native Tracer + DX12 Present1 Overlay"]
        CoreDLL -- "x64 Inline Hook (0x03DE2550)" --> ScriptThread["Game Script Thread + 6,829/6,829 Verified Natives"]
    end

    subgraph LinuxLive["Linux x64 Runtime (ubuntu-latest CI Verified)"]
        LinuxRunner["Linux Runner (xmem / Linux Vesper)"] -- "LD_PRELOAD" --> CoreSO["libvise_core.so (POSIX Signal Guard + ms_abi)"]
        CoreSO -- "W^X Inline Hook (0x03DE2550)" --> ScriptThread
    end

    subgraph Offline["Automated Test Suite (CTest — Win + Linux CI)"]
        OfflineHost["Offline Hosts (smoke / mod-test / sdk-host / dx12-fixture)"] --> OfflineCore["vise::offline_core"]
    end

    CoreDLL -- "C ABI" --> ViseMenu["vise-menu.asi (402 Vehicles, Missions, DualSense SDL3)"]
    CoreDLL -- "C ABI" --> ViseConsole["vise-console.asi (~ Live Native Console + Log Feed)"]
    CoreDLL -- "C ABI" --> ViseVfs["vise-vfs.asi (Early Layer 1 + Layer 2 Stream/Addons)"]
    CoreDLL -- "C ABI" --> Compat["ViceHook.dll + ScriptHook-VI Plugins"]
    CoreDLL -- "C ABI" --> NativeMods["plugins/*.asi (C11 / C++20)"]
    CoreSO -- "C ABI" --> LinuxMods["plugins/*.so (C11 / C++20)"]
    CoreDLL -- "C ABI" --> LuauASI["vise-luau.asi (KERNEL32-only)"]
    CoreSO -- "C ABI" --> LuauSO["libvise-luau.so"]
    OfflineCore -- "C ABI" --> NativeMods
    OfflineCore -- "C ABI" --> LuauASI
    OfflineCore -- "C ABI" --> LuauSO
    LuauASI --> Scripts["scripts/*.luau (Hot-Reload + GameUI + Spawn Hooks + 3D Audio)"]
    LuauSO --> Scripts
```

</div>

للتفاصيل راجع [بنية المشروع](docs/architecture.md) و[مرجع المحرك ونظام الكيانات](docs/architecture/gta6-scarlett-ecs-reference.md) و[مواصفات الواجهة الثنائية](docs/abi.md) و[معالجات الدوال](docs/hooks.md) و[استدعاء دوال اللعبة](docs/natives-abi-1.1.md) و[دليل لينكس](docs/linux-runner-guide.md).

</details>

## التثبيت والتشخيص باستخدام `vise-manage`

تعمل [أداة الإدارة](scripts/vise-manage.py) ببايثون 3 دون حزم إضافية. يمكنك استدعاؤها عبر PowerShell أو Bash لتثبيت VISE وفحص المشغّل والسجل وإدارة الإضافات وإنشاء المشاريع والبحث في فهرس الدوال محليًا.

**عند الرجوع إلى إصدار أقدم** احتفظ بنسخة من القراج والإعدادات وملفات اللغة المخصصة. إذا ثبّت الحزمة باستخدام `vise-manage`، فاستخدم أداة الإزالة من الإصدار المثبّت حاليًا قبل تشغيل أي أداة من الإصدار الأقدم. قد تحذف الأداة القديمة سجل التثبيت دون استعادة ملفات لغات لا تعرفها مثل `ar.json` أو `ko-KR.json` أو `vi.json`.

من جذر المستودع، استبدل `<runner>` بمسار المشغّل وعاين التغييرات أولًا.

<div dir="ltr">

```bash
python scripts/vise-manage.py uninstall --target "<runner>" --dry-run
```

</div>

إذا كانت المعاينة صحيحة، نفّذ الإزالة بالأمر التالي.

<div dir="ltr">

```bash
python scripts/vise-manage.py uninstall --target "<runner>"
```

</div>

تحقق من بقاء ترجماتك في `plugins/locales/` قبل تثبيت الإصدار القديم. إذا سبق أن حذفت الأداة القديمة سجل التثبيت، احتفظ بنسخة من الملف الحالي ثم استعد ترجمتك يدويًا من نسختك الاحتياطية أو من `ar.json.pre-vise.bak` إن وجد.

استبدل مسارات الأمثلة وأسماء الأرشيفات بأسماء الملفات التي نزّلتها. يعرض الخيار `--dry-run` ما سيغيّره التثبيت.

<div dir="ltr">

```powershell
# Windows (VODKA / LarpCity / DILIH / ReVIctory) — preview install, install, diagnose, and lookup natives offline
.\scripts\vise-manage.ps1 install  --target "F:\gta6\VODKA" --bundle .\VISE-Runner-Bundle-0.6.0-windows-x64.zip --dry-run
.\scripts\vise-manage.ps1 install  --target "F:\gta6\VODKA" --bundle .\VISE-Runner-Bundle-0.6.0-windows-x64.zip
.\scripts\vise-manage.ps1 doctor   --target "F:\gta6\VODKA"
.\scripts\vise-manage.ps1 lookup   SET_PLAYER_WANTED_LEVEL
.\scripts\vise-manage.ps1 validate --strict --check
```

</div>

<div dir="ltr">

```bash
# Linux (PengVIn / xmem / Linux Vesper) — install tarball, run diagnostics, and launch
./scripts/vise-manage.sh install --target /opt/xmem --bundle ./VISE-Linux-Runner-Bundle-0.6.0-linux-x64.tar.gz
./scripts/vise-manage.sh doctor  --target /opt/xmem
LD_PRELOAD=/opt/xmem/libvise_core.so /opt/xmem/xmem --game /path/to/game_scarlett_master.exe
```

</div>

## تطوير تعديل

ابدأ من [دليل المطوّر في خمس دقائق](docs/modder-quickstart.md). يشرح إنشاء مشروع مع `--with-vscode` واستيراد المكتبات المعزولة عبر `require()` وإضافة عناصر التحكم إلى قائمة VISE. تتبع إضافات الواجهة في [سجل التغييرات](CHANGELOG.md).

### إنشاء مشروع بأمر واحد

اختر C++20 أو C11 أو Luau عبر [PowerShell](scripts/create-vise-mod.ps1) أو [Bash](scripts/create-vise-mod.sh). يدعم `vise-manage new-mod --with-vscode` أيضًا إعداد محرر VS Code مع `luau-lsp`.

<div dir="ltr">

```powershell
# Windows (PowerShell) — supports -Language cpp | c | luau
.\scripts\create-vise-mod.ps1 -Name MyMod -Language cpp -OutDir .\my-mod -Author "YourName"
.\scripts\create-vise-mod.ps1 -Name MyLuauMod -Language luau -OutDir .\my-luau-mod -Author "YourName"
```

</div>

<div dir="ltr">

```bash
# Linux / Bash — supports --lang cpp | c | luau
./scripts/create-vise-mod.sh --name MyMod --lang cpp --out ./my-mod --author "YourName"
./scripts/create-vise-mod.sh --name MyLuauMod --lang luau --out ./my-luau-mod --author "YourName"
```

</div>

### سكربتات Luau وإعادة التحميل

ضع السكربت في `scripts/`. يلتقط `vise-luau.asi` على ويندوز أو `libvise-luau.so` على لينكس التغييرات بعد استقرار الملف. إذا أخفق سكربت في التحليل أو التنفيذ، يعزل المحمّل خطأه عن السكربتات الأخرى.

راجع [أمثلة Luau العملية](docs/luau-cookbook.md) و[إعدادات VS Code المقترحة](sdk/vscode/settings.recommended.json) و[مقتطفات المحرر](sdk/vscode/). شغّل التحقق الصارم من جذر المستودع.

<div dir="ltr">

```bash
python scripts/validate-luau-scripts.py --strict --check
```

</div>

تضم [مكتبة السكربتات](scripts/lib/) وحدات مثل `vise_helpers` و`math_helpers` و`vehicle_helpers` و`menu_bridge` و`prompt_helpers` و`list_menu_helpers`. يضم [دليل الأمثلة](scripts/examples/README.md) جدول الاختصارات.

- [`leonida_tour.luau`](scripts/examples/leonida_tour.luau) — جولة في عشرة معالم في ليونيدا مع حفظ التقدم وإرسال الأحداث.
- [`stunt_vehicle_plus.luau`](scripts/examples/stunt_vehicle_plus.luau) — تسارع صاروخي وقفز وإعادة المركبة إلى وضعها الصحيح وإصلاح الإطارات.
- [`storm_director.luau`](scripts/examples/storm_director.luau) — ضبط الأعاصير وارتفاع الأمواج من 0 إلى 12 على مقياس بوفورت.
- [`gravity_sandbox.luau`](scripts/examples/gravity_sandbox.luau) — تجربة الجاذبية الموجهة بالكاميرا والطفو والحركة البطيئة.
- [`native_inspector.luau`](scripts/examples/native_inspector.luau) — فحص موقع الكيان واتجاهه ونموذجه وحفظ المواقع في JSON.
- [`protagonist_switcher.luau`](scripts/examples/protagonist_switcher.luau) — التبديل بين جيسون ولوسيا عبر `PLAYER::_CHANGE_PLAYER_TO_PED`.
- أمثلة أخرى [`super_powers.luau`](scripts/examples/super_powers.luau), [`session_logger_hud.luau`](scripts/examples/session_logger_hud.luau), [`freecam.luau`](scripts/examples/freecam.luau), [`chaos_guns.luau`](scripts/examples/chaos_guns.luau), [`world_director.luau`](scripts/examples/world_director.luau), [`vehicle_sandbox.luau`](scripts/examples/vehicle_sandbox.luau), [`ped_companions.luau`](scripts/examples/ped_companions.luau), [`vise_trainer.luau`](scripts/examples/vise_trainer.luau), [`custom_hud_example.luau`](scripts/examples/custom_hud_example.luau), [`heartbeat.luau`](scripts/examples/heartbeat.luau) و[`state_machine.luau`](scripts/examples/state_machine.luau).

تجد تعريفات الدوال البالغ عددها 6829 في [ملف أنواع Luau](sdk/luau/vise.d.luau).

في هذا المثال يؤدي ضغط `F8` إلى تقديم الوقت في اللعبة ساعتين، ثم يحفظ السكربت الساعة الجديدة ويرسل الحدث `clock:advanced`.

<div dir="ltr">

```lua
if not vise.native.available() then
    vise.log("natives unavailable; running offline")
    return
end

vise.on_tick(function()
    if vise.input.just_pressed("F8") then
        local ok_h, h = pcall(vise.native.call, "CLOCK::GET_CLOCK_HOURS", "->i32")
        local ok_m, m = pcall(vise.native.call, "CLOCK::GET_CLOCK_MINUTES", "->i32")
        if ok_h and ok_m then
            local next_h = (h + 2) % 24
            pcall(vise.native.call, "CLOCK::SET_CLOCK_TIME", "i32,i32,i32,b->", next_h, m, 0, false)
            vise.storage.set("last_hour", next_h)
            vise.events.emit("clock:advanced", { hour = next_h, minute = m })
            vise.log(string.format("Clock -> %02d:%02d", next_h, m))
        end
    end
end)
```

</div>

### إضافة أصلية بلغة C++20

اتبع [دليل حزمة التطوير](docs/sdk-quickstart.md) أو ابدأ من [مثال الإضافة الأصلية](examples/cpp-native-mod/) أو [مثال لوحة البيانات](examples/cpp-telemetry-hud/). توفر الترويسة [`vise_game.hpp`](sdk/include/vise_game.hpp) واجهات للاعب والمركبات والكاميرا والمهام والعالم، وتضم [`vise_natives.hpp`](sdk/include/vise_natives.hpp) فهرس الدوال. تكون الإضافة بامتداد `.asi` على ويندوز و`.so` على لينكس.

<div dir="ltr">

```cpp
#include <vise_game.hpp>

namespace {

vise::Host g_host(nullptr);
vise_handle_t g_tick{};

void VISE_CALL on_tick(void*, double)
{
    const vise::game::NativeInvoker inv(g_host);
    if (!inv.ready())
        return;

    const auto player = vise::game::Player::local(inv);
    if (const auto veh = player.current_vehicle(); veh.valid()) {
        veh.add_mod_item("NITROUS_BOOST_BASIC"); // 1.0.2.1 hash-addressed Mod Shop
        veh.repair();
    }
}

} // namespace

VISE_PLUGIN_ENTRY(const vise_host_api_v1* host, vise_plugin_info_v1* info)
{
    const vise::Host api(host);
    if (const auto status = api.check(); status != VISE_OK)
        return status;
    if (!api.has_capability("script_tick"))
        return VISE_ERR_NOT_SUPPORTED;
    if (const auto status = vise::fill_info(info, "example-asi", "0.2.0", "author");
        status != VISE_OK)
        return status;
    if (const auto status = api.register_tick(&on_tick, nullptr, &g_tick);
        status != VISE_OK)
        return status;

    g_host = api;
    g_host.log(VISE_LOG_INFO, "example-asi loaded");
    return VISE_OK;
}

VISE_PLUGIN_SHUTDOWN(const vise_host_api_v1* host)
{
    if (g_host.get() != host)
        return;
    g_host.unregister_tick(g_tick);
    g_host = vise::Host(nullptr);
}
```

</div>

<details>
<summary><strong>مثال إضافة بلغة C11</strong></summary>

<div dir="ltr">

```c
#include <vise.h>
#include <string.h>

static const vise_host_api_v1 *g_host;
static vise_handle_t g_tick;

static vise_str_view_t str_view(const char *s)
{
    const vise_str_view_t v = {s, strlen(s)};
    return v;
}

static void VISE_CALL on_tick(void *user, double dt_seconds)
{
    (void)user;
    if (dt_seconds > 0.0)
        g_host->log(g_host->ctx, VISE_LOG_INFO, str_view("c11 tick"));
}

VISE_PLUGIN_ENTRY(const vise_host_api_v1 *host, vise_plugin_info_v1 *info)
{
    vise_status_t status;
    if (!vise_host_compatible(host))
        return VISE_ERR_ABI_MISMATCH;
    if (!info || !host->log || !host->register_tick || !host->unregister_tick)
        return VISE_ERR_INVALID_ARG;

    status = host->register_tick(host->ctx, on_tick, NULL, &g_tick);
    if (status != VISE_OK)
        return status;

    *info = (vise_plugin_info_v1){
        sizeof(*info), VISE_ABI_MAJOR, VISE_ABI_MINOR,
        str_view("example-c11"), str_view("0.2.0"), str_view("author")
    };
    g_host = host;
    return VISE_OK;
}

VISE_PLUGIN_SHUTDOWN(const vise_host_api_v1 *host)
{
    if (!g_host || host != g_host)
        return;
    host->unregister_tick(host->ctx, g_tick);
    g_host = NULL;
}
```

</div>

</details>

## البناء والاختبار

يتطلب البناء CMake بإصدار `3.24` أو أحدث. استخدم على ويندوز x64 بيئة Visual Studio 2022 مع `MSVC 19.44+`، وعلى لينكس x64 مترجم `GCC 11+` أو `Clang 14+` يدعم C++20.

### بناء ويندوز

لبناء قائمة تدعم اتصال الحروف العربية وترتيب النص ثنائي الاتجاه، استخدم Windows SDK يتضمن الترويسة `icu.h`. ينجح البناء دونها لكن معالجة العربية لن تكون مفعّلة.

<div dir="ltr">

```powershell
# Windows x64 — Configure the full suite (core, adapters, hosts, vise-menu.asi, Luau, DX12 overlay)
cmake -S . -B build -A x64 `
  -DVISE_BUILD_HOSTS=ON `
  -DVISE_BUILD_PLUGINS=ON `
  -DVISE_BUILD_ADAPTERS=ON `
  -DVISE_BUILD_LUAU_TESTS=ON `
  -DVISE_BUILD_LUAU_PLUGIN=ON `
  -DCMAKE_COMPILE_WARNING_AS_ERROR=ON

# Build and run all 152 offline/ABI/fuzz/unit CTests in Release
cmake --build build --config Release --parallel 4
ctest --test-dir build -C Release --output-on-failure --no-tests=error

# Run repo integrity check, Python validator, profiler & CLI unit suites
python scripts/check-repo-integrity.py
python scripts/validate-luau-scripts.py --strict --check
python scripts/test-validate-luau.py
python scripts/test-luau-prof.py
python scripts/test-vise-manage.py
```

</div>

### بناء لينكس

<div dir="ltr">

```bash
# Linux x64 — Build native libvise_core.so (LD_PRELOAD), libvise-luau.so, offline hosts, and all Linux + Luau CTests
cmake -S . -B build-linux -DCMAKE_BUILD_TYPE=Release \
  -DVISE_BUILD_HOSTS=ON -DVISE_BUILD_PLUGINS=ON -DVISE_BUILD_ADAPTERS=ON \
  -DVISE_BUILD_LUAU_PLUGIN=ON -DVISE_BUILD_LUAU_TESTS=ON \
  -DCMAKE_COMPILE_WARNING_AS_ERROR=ON
cmake --build build-linux --parallel 4
ctest --test-dir build-linux --output-on-failure --no-tests=error
```

</div>

<details>
<summary><strong>التجهيز على المشغّل وخيارات CMake وإنشاء الحزم وتثبيت حزمة التطوير</strong></summary>

#### تجربة البناء على مشغّل ويندوز

يسجل السكربت الملفات التي ينسخها كي يزيلها خيار `-Clean` لاحقًا. نفّذ أمر التنظيف عندما تريد إنهاء التجربة.

<div dir="ltr">

```powershell
# Manifest-tracked, reversible staging (copies xinput1_4.dll, vise_core.dll, profiles, vise-menu.asi, vise-luau.asi, scripts)
powershell -ExecutionPolicy Bypass -File ./scripts/stage-victory-test.ps1 `
  -StageDir "F:\path\to\runner" -BuildDir build -Config Release -IncludeLuau -IncludeMenu

# Cleanly remove only VISE-staged files
powershell -ExecutionPolicy Bypass -File ./scripts/stage-victory-test.ps1 `
  -StageDir "F:\path\to\runner" -Clean
```

</div>

#### خيارات CMake

| الخيار | القيمة الافتراضية | الوظيفة |
| --- | :---: | --- |
| `VISE_BUILD_CORE` | `OFF` | بناء مكتبة `vise::offline_core` وواجهة DX12 على ويندوز |
| `VISE_BUILD_HOSTS` | `OFF` | بناء مضيفات الاختبار المحلية واختبارات CTest وبيئة DX12 التجريبية |
| `VISE_BUILD_PLUGINS` | `OFF` | بناء الإضافات الأصلية ومنها `hello.asi` و`vise-menu.asi` على ويندوز |
| `VISE_BUILD_MENU_PLUGIN` | `ON` (Win) | بناء القائمة واختباراتها وأداة معاينتها. يتطلب تفعيل الإضافات |
| `VISE_BUILD_VFS_PLUGIN` | `ON` | بناء `vise-vfs.asi` لاستبدال الملفات وأصول البث. يتطلب تفعيل الإضافات |
| `VISE_BUILD_MNK_PLUGIN` | `ON` | بناء `vise-mnk.asi` لمحاكاة يد التحكم بالفأرة ولوحة المفاتيح. يتطلب تفعيل الإضافات |
| `VISE_BUILD_TEXTURES_PLUGIN` | `ON` (Win) | بناء إضافة الخامات `vise-textures.asi`. يتطلب تفعيل الإضافات |
| `VISE_BUILD_ADAPTERS` | `OFF` | بناء ملفات التحميل والنواة في ويندوز أو `libvise_core.so` في لينكس |
| `VISE_BUILD_LUAU_PLUGIN` | `OFF` | بناء مشغّل Luau ومضيفات سطر الأوامر وإعداد أرشيف CPack |
| `VISE_BUILD_LUAU_TESTS` | `OFF` | تشغيل اختبارات Luau على ويندوز ولينكس. يتطلب تفعيل المضيفات |
| `VISE_ENABLE_IMGUI_OVERLAY` | `ON` (Win) | تضمين عارض Dear ImGui في `vise::dx12_overlay` |

#### إنشاء حزم التوزيع والتحقق منها

عدّل رقم الإصدار في اسم ملف ZIP ليتطابق مع الملف الناتج من CPack.

<div dir="ltr">

```powershell
# Standalone offline Luau + SDK ZIP (KERNEL32.dll-only binaries)
cpack --config build/CPackConfig.cmake -C Release -B build/dist
./scripts/verify-offline-luau-package.ps1 `
  -Archive build/dist/VISE-Offline-Luau-0.1.0-windows-x64.zip `
  -BuiltPlugin build/plugins/luau/Release/vise-luau.asi `
  -BuiltDemo build/hosts/offline-demo/Release/vise-offline-demo.exe `
  -BuiltSdkHost build/hosts/offline-demo/Release/vise-sdk-host.exe

# Drop-in Windows runner bundle ZIP (includes 6,829-native 1.0.2.1 catalog, vise-menu.asi, and Luau scripts)
powershell -ExecutionPolicy Bypass -File ./scripts/package-runner-bundle.ps1 -BuildDir build -Config Release
```

</div>

<div dir="ltr">

```bash
# Drop-in Linux runner bundle tarball (libvise_core.so, libvise-luau.so, profiles, scripts)
./scripts/package-linux-bundle.sh --build-dir build-linux
```

</div>

#### تثبيت ترويسات حزمة التطوير

يمكن للمشروع المستهلك استخدام `find_package(VISE 0.1 CONFIG REQUIRED)` بعد تحديد مسار التثبيت.

<div dir="ltr">

```powershell
cmake -S . -B build/sdk
cmake --install build/sdk --prefix "C:/path/to/VISE-SDK"
```

</div>

</details>

## بنية المستودع

<details>
<summary><strong>تصفح المجلدات ووظيفة كل مجلد</strong></summary>

| المسار | المحتوى |
| --- | --- |
| [`sdk/`](sdk/) | واجهة C11 وطبقة C++20 وفهرس الدوال وملفات تعريف الأنواع |
| [`core/`](core/) | نواة التشغيل والتعامل مع الدوال والمضيفات وواجهة DX12 |
| [`compat/`](compat/) | توافق ViceHook وScriptHook-VI |
| [`adapters/`](adapters/) | محمّل ويندوز وطبقة التحميل المسبق في لينكس |
| [`plugins/vise-menu/`](plugins/vise-menu/) | القائمة والقراج واللغات والأدوات المدمجة |
| [`plugins/vise-console/`](plugins/vise-console/) | وحدة أوامر اللعبة وقراءة السجل |
| [`plugins/luau/`](plugins/luau/) | محمّل Luau وحدود تنفيذ السكربتات |
| [`plugins/vise-vfs/`](plugins/vise-vfs/) | استبدال الملفات وتسجيل الأصول الإضافية |
| [`plugins/vise-mnk/`](plugins/vise-mnk/) | دعم الفأرة ولوحة المفاتيح ومحاكاة يد التحكم |
| [`plugins/vise-textures/`](plugins/vise-textures/) | تحميل الخامات المخصصة |
| [`plugins/hello-asi/`](plugins/hello-asi/) | مثال مبسط لإضافة أصلية |
| [`examples/`](examples/) | مشاريع C++20 مستقلة، منها [لوحة البيانات](examples/cpp-fiber-hud-mod/) و[معالجات الدوال](examples/cpp-hook-mod/) و[رسائل الهاتف](examples/cpp-v032-messenger/) |
| [`profiles/`](profiles/) | ملفات تعريف الإصدار بصيغة JSON وفهرس الدوال |
| [`hosts/`](hosts/) | مضيفات اختبارات التحميل والسكربتات وحزمة التطوير وDX12 |
| [`scripts/`](scripts/) | أدوات الإدارة والتثبيت والتحقق ومكتبات Luau و[أمثلتها](scripts/examples/) |
| [`site/`](site/) | مصدر بوابة المطوّرين وفهرس الدوال القابل للبحث |
| [`docs/`](docs/) | أدلة المستخدمين والمطوّرين ووثائق المحرك والاختبارات |

</details>

## الوثائق

### اختر دليلًا حسب المهمة

| المهمة | الدليل | المحتوى |
| --- | --- | --- |
| التحكم | [الفأرة ولوحة المفاتيح](docs/mnk-controls.md) | المفاتيح وحساسية التصويب وملف الإعدادات |
| ملفات اللعبة | [الملفات والبث](docs/vfs-modding-guide.md) | إضافة الأصول واستبدالها عبر VFS |
| السكربتات | [أمثلة Luau](docs/luau-cookbook.md) | إعادة التحميل والمكتبات والواجهات |
| المجسمات | [مجسمات مخصصة](docs/custom-props.md) | إنشاء المجسمات واستخدامها في السكربتات |
| الشخصيات | [الشخصيات والهياكل](docs/custom-peds.md) | إعداد نموذج متوافق مع هيكل الشخصية |
| الخامات | [خامات مخصصة](docs/custom-textures.md) | إنشاء ملفات الخامات وتعيينها |
| الأسلحة | [أسلحة مخصصة](docs/custom-weapons.md) | تسجيل سلاح من قالب |
| الحركات | [العظام وبيانات الأسلحة](docs/pose-and-weapon-natives.md) | دوال الوضعيات وخصائص الأسلحة |
| المركبات | [إضافات المركبات](docs/vehicle-addons.md) · [Vehicle Forge](https://github.com/zexrox/vehicle-forge) | تثبيت نماذج GLB وglTF واستدعاؤها |
| القيادة | [تعديل المركبات والقطع](docs/vehicle-tuning-and-parts.md) | فحص القطع وتعديل خصائص القيادة واستعادة القيم |
| الاختبار | [اختبار التعديل](docs/mod-testing.md) | محاكاة اللعبة باستخدام `vise-manage test` |
| البرمجة | [بدء استخدام C وC++](docs/sdk-quickstart.md) · [الدوال المدمجة](docs/cpp-builtins-sdk.md) | الترويسات وCMake وأدوات اختبار المضيف |
| التشخيص | [وحدة الأوامر](docs/native-console.md) · [تتبع الاستدعاءات](docs/native-tracer.md) | البحث في الدوال وتصدير النتائج |
| نقل الإضافات | [التوافق](docs/compat-layer.md) · [دليل الانتقال](docs/migrating-to-vise.md) | نقل المشاريع القائمة إلى VISE |
| المشغّلات | [تكامل مدير التعديلات](docs/launcher-integration.md) | التعرف على المجلدات وقراءة بيانات الحزمة |

### أدلة إضافية وأمثلة

- [إنشاء أول تعديل في خمس دقائق](docs/modder-quickstart.md)
- [سجل التغييرات وتواريخ الإصدارات](CHANGELOG.md)
- [دليل البدء على ويندوز ولينكس](docs/getting-started.md)
- [ملاحظات الإصدار 0.6.0](docs/releases/v0.6.0.md) · [0.5.2](docs/releases/v0.5.2.md) · [0.5.0](docs/releases/v0.5.0.md) · [0.4.0](docs/releases/v0.4.0.md) · [0.3.2](docs/releases/v0.3.2.md) · [0.3.1](docs/releases/v0.3.1.md) · [0.3.0](docs/releases/v0.3.0.md) · [0.2.0](docs/releases/v0.2.0.md)
- [اعتراض الاستدعاء](docs/spawn-intercept.md) · [مكتبات اللعب](docs/gameplay-libs.md) · [مسارات GPS](docs/gps-route.md) · [أطقم المركبات](docs/vehicle-kits.md) · [أدوات المطوّر](docs/modder-dx.md)
- [دليل تطوير التعديلات وواجهات Luau](docs/modding-guide.md)
- [المثبّت والتشخيص وإدارة التعديلات](docs/installer-cli.md)
- [قائمة VISE ومفاتيح التحكم وبناء الإضافة](plugins/vise-menu/README.md)
- [استبدال الملفات الفردية وأصول البث](plugins/vise-vfs/README.md)
- [تثبيت المركبات الإضافية واستدعاؤها](docs/vehicle-addons.md)
- [حزمة البداية لسكربتات Luau](scripts/examples/README.md) · [المكتبات المساعدة](scripts/lib/)
- [مرجع واجهة اللعبة وإشعاراتها](docs/ui/README.md)
- [معالجات دوال اللعبة](docs/hooks.md)
- [مثال C++20 على تسجيل معالج دالة](examples/cpp-hook-mod/README.md)
- [قالب إضافة C++20](examples/cpp-native-mod/README.md)
- [مثال لوحة بيانات فورية](examples/cpp-telemetry-hud/README.md)
- [مثال تطبيق رسائل الهاتف](examples/cpp-v032-messenger/README.md)
- [دليل تشغيل لينكس وPengVIn](docs/linux-runner-guide.md)

### مراجع محرك اللعبة وفهرس دوال الإصدار `1.0.2.1`

- [مرجع بنية المحرك ونظام المكوّنات والكيانات](docs/architecture/gta6-scarlett-ecs-reference.md)
- [تقرير مقارنة الواجهة بفهرس vi-natives](docs/ragetools-diff-report.md)
- [ملف الفروق بصيغة JSON](docs/ragetools-pr-patches.json) · [أداة التصدير](scripts/export-vi-natives-patch.py)
- [الدوال غير المسماة في الجولة الأولى](docs/re-deep/discovered-unnamed-natives.md) · [الجولة الثانية](docs/re-deep/discovered-unnamed-natives-pass2.md) · [الجولة الثالثة](docs/re-deep/discovered-unnamed-natives-pass3.md) · [المرشحة للاعتماد](docs/re-deep/promotion-candidates-v0.3.md)
- [فهرس الشخصيات والمركبات وخريطة ليونيدا](docs/re-deep/scarlett-1.0.2.1-assets.md)
- [التبديل بين الشخصيات وتعديل المركبات](docs/re-deep/player-swap-and-mods-1.0.2.1.md)
- [الانفجارات والراديو والأسلحة والذخيرة](docs/re-deep/explosions-radio-weapons-1.0.2.1.md)
- [دورات الإضاءة والمؤثرات والمواقع الداخلية والمجسمات](docs/re-deep/interiors-props-timecycles-1.0.2.1.md)
- [المطاردة واستجابة الشرطة وأنظمة العالم](docs/re-deep/law-peds-world-1.0.2.1.md)
- [الكاميرا والواجهة وعلامات الخريطة وبث النماذج](docs/re-deep/cam-hud-streaming-1.0.2.1.md)
- [فيزياء المركبات والقيادة والنيترو والوقود والأبواب والنوافذ والإضاءة](docs/re-deep/vehicle-physics-controls-1.0.2.1.md)
- [المخزون وخانات الأسلحة والمال والقتال](docs/re-deep/inventory-weapons-combat-1.0.2.1.md)
- [الطقس والرياح والبلل والوقت والماء والمحيط](docs/re-deep/weather-time-water-1.0.2.1.md)
- [خصائص الشخصيات والقتال وفيزياء السقوط والحركات](docs/re-deep/ped-flags-anims-tasks-1.0.2.1.md)
- [نظام ملفات RAGE9 وبث الأصول وإدارة الحزم](docs/re-deep/rage9-fidevice-vfs-1.0.2.1.md)
- [الملابس ونماذج الشخصيات واستدعاء المجسمات](docs/re-deep/wardrobe-ped-models-1.0.2.1.md)
- [مزامنة فهرس دوال اللعبة](docs/ragetools-sync.md)
- [الدوال التي تحقق منها المشروع بالتفكيك](docs/natives-verified-1.0.2.1.md) · [ملفات التحليل التفصيلية](docs/re-shards/)

### مكونات إطار العمل والتحقق منها

- [مصفوفة التحقق داخل اللعبة](docs/live-verification.md)
- [مسار القصة وحماية ملفات الحفظ](docs/story-flow.md)
- [استدعاء الدوال والواجهات](docs/natives-abi-1.1.md)
- [بنية المشروع ومراحل بدء التشغيل](docs/architecture.md)
- [مواصفات واجهة C وقواعد التوافق](docs/abi.md)
- [تكامل المشغّل مع VISE](docs/runner-integration.md)
- [دورة حياة الجلسة وعزل أخطاء الإضافات](core/README.md)
- [مضيفات الاختبار المحلية وبيئة DX12](hosts/README.md)
- [إضافة Luau ودليل التجربة على ويندوز](plugins/luau/README.md)
- [قائمة التحقق قبل نشر إصدار](docs/offline-release-checklist.md)
- [دليل المساهمة وقواعد تقديم طلبات الدمج](CONTRIBUTING.md)

## المساهمون والترخيص

- **reditec** ([SparkIV](https://github.com/reditec/SparkIV) & [OpenRage](https://github.com/reditec/openrage), MIT) — الأبحاث المفتوحة عن معالجات الدوال وجداول عناوينها في إصدار 1.0.2.1.
- **zexrox** ([vise-forge](https://github.com/zexrox/vise-forge), MIT & [vehicle-forge](https://github.com/zexrox/vehicle-forge)) — بنية اكتشاف [المركبات الإضافية](docs/vehicle-addons.md) وتحميلها واستدعائها.
- **ragetools** ([vi-natives](https://github.com/ragetools/vi-natives) & [rage.tools](https://rage.tools/#/gta6/natives)) — توحيد أسماء الدوال ونطاقاتها وبيانات الثقة في الفهرس.
- **DeadlineEm** ([RAGE-Tools](https://github.com/Deadlineem/RAGE-Tools) & [ragetools.stt.to](https://ragetools.stt.to/)) — إنشاء RAGE-Tools والقوائم العامة الأولى لدوال اللعبة مع [vi-natives](https://github.com/ragetools/vi-natives).
- **ikt32** ([GTAVMenuBase](https://github.com/ikt32/GTAVMenuBase), MIT) — تصميم قوائم التفاعل الذي استلهمت منه [قائمة VISE](plugins/vise-menu/) توزيع العناصر.
- **ACDevkit** ([Kerosene](https://github.com/ACDevkit/Kerosene) & [ViceHook](https://github.com/ACDevkit/ViceHook), MIT) — أنماط استدعاء الشخصيات غير المتزامنة وخيارات التدريب واللياقة وأدوات التجربة.
- **joeplenty** ([menyoo-dx12](https://github.com/joeplenty/menyoo-dx12), MIT) — مرجع فرز المجسمات حسب أبعادها في العالم.
- **shyncf-source** ([gta6-runtime-hashes](https://github.com/shyncf-source/gta6-runtime-hashes)) — بيانات معالم ليونيدا ومتاجرها وسيناريوهات الشخصيات.
- **ApolloVulpez** ([QuicksilverVI](https://github.com/ApolloVulpez/QuicksilverVI), MIT) — دراسة فيزياء المحرك والتصادم وتوقيت الحركة المستخدمة في الجري السريع.
- **Dear ImGui** ([ocornut/imgui](https://github.com/ocornut/imgui), MIT) و**Luau** ([luau-lang/luau](https://github.com/luau-lang/luau), MIT) — رسم الواجهة وتشغيل السكربتات في بيئة معزولة.

- انضم إلى [مجتمع VISE على Fluxer](https://fluxer.gg/qVj9nZUv) لطلب المساعدة ومشاركة السكربتات ومتابعة الإصدارات.
- المشروع مخصص **للعب الفردي دون اتصال** وفق [رخصة MIT](LICENSE). لا يحتوي المستودع على ملفات اللعبة التنفيذية أو أصولها أو تفريغات ذاكرتها أو مفاتيحها. يتطلب الاستخدام امتلاك نسخة قانونية من اللعبة.

## دعم التطوير

المشروع مجاني ومفتوح المصدر بموجب رخصة MIT. يمكن لمن يرغب دعم المطوّر بالتبرع الاختياري عبر العنوان المنشور في [النسخة الإنجليزية](README.md#support-development).

</div>
