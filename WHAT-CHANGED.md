# What changed in the engine and the launcher

**[بالعربية](#ما-الذي-تغيّر-في-المحرك-والمشغّل)** · **[English](#english)**

Up to build 31, 31 December 2026. What each update brings to the player is in [RELEASE-NOTES.md](RELEASE-NOTES.md). The makers of every part, and the licences, are in [THIRD-PARTY-NOTICES.txt](THIRD-PARTY-NOTICES.txt).

---

<div dir="rtl">

# ما الذي تغيّر في المحرك والمشغّل

حتى البناء 31، بتاريخ 31 ديسمبر 2026.

## المحرك الرئيسي: Sunline Engine 5.0

جديد البناء 31. يُبنى من مصدره المفتوح (الإصدار 1.1.0 من مطوّريه)، ثم نضيف إليه تعديلاتنا في ملف واحد: [sunline-engine-5.patch](patches/sunline-engine-5.patch). المحركان في مجلد واحد، ولهما الحفظ والإعدادات والمودات نفسها، ولكل منهما شيدرز خاصة به.

| التعديل | ماذا يفعل | أين |
|---|---|---|
| الشيدرز قبل اللعبة | تبقى نافذة اللعبة مخفية حتى تجهز الشيدرز، ويظهر التقدّم داخل Sunline | `lifecycle.rs` ‏`host.rs` ‏`make.rs` |
| تشغيل اللعبة المعرّبة | يقبل المحرك ملف التشغيل الذي عدّله التعريب، ومعه Native. وتعمل معه حمايات المحرك من الأعطال كما تعمل مع الملف الأصلي | `prepare.rs` ‏`native.rs` |
| قوائم المحرك بالعربية | F10 وF9 والتنبيهات ونوافذ Native بالعربية ومن اليمين إلى اليسار، بنحو 2000 نص وخط عربي مدمج | `overlay/lang.rs` ‏`overlay/canvas.rs` ‏`panels/paint.rs` |
| تفريغ الرام | عند انخفاض الرام يعيد إلى ويندوز ما لا تستخدمه اللعبة، بالتدريج ودون حذف محتواه. له مفتاح إيقاف | `sunline_ram.rs` |
| زر F7 | يُترك لقائمة الإنجازات وهي مفعّلة، فلا يقلب منظور الشخصية معها | `gameinput.rs` |
| الشكل والاسم | شعار Sunline وأيقونته واسم المحرك في كل قوائمه ورسائله | `tequila_ui.rs` ‏`exe_icon.rs` |
| سطر الأداء | F9 سطر صغير بألوان Sunline في أعلى يسار الشاشة، يختار اللاعب أرقامه. واللوحة الأصلية تعود من Sunline | `overlay/minibar.rs` ‏`overlay/perf.rs` |

ويشغّله Sunline كما يشغّل 4.0: طابور الحسابات الثاني متوقف، والدقة تُرسل عند التشغيل، وMFG Unlocker يعمل عند الحاجة، وإصلاح البحر لكروت AMD. ويُختار Native بمفتاحه، وإن تعذّر تشغيله أكمل المحرك بالطريقة العادية وحده.

### ما جاء مع 1.1.0

إصلاحات مطوّري المحرك، والأرقام من أجهزتهم.

| | قبل | الآن |
|---|---|---|
| الحفظ فوق 30 إطارًا | قد يستسلم قبل أن يجد مكانًا في الذاكرة | ينتظر المدة نفسها عند أي عدد إطارات |
| النقاط في الشجر والشعر والظلال | ثمانية أشكال تتكرر فتبقى في الصورة | 64 شكلًا، فتختفي مع DLSS |
| إنارة الشوارع ليلًا | تضيء الأرض حتى 60 مترًا | حتى 850 مترًا |
| أمواج الماء الضحل | أسرع من اللازم فوق 30 إطارًا | بسرعتها الصحيحة |
| حلقة قد لا ينهيها الكرت | ممكنة | لها حارس |
| الكاميرا من خلف اللاعب | زاوية اللعبة فقط | من 70 إلى 120 درجة، من Sunline أو F10 |
| مفاتيح F3 وF5 وF6 وF7 وF8 | ثابتة | تُغيَّر أو تُلغى من F10 |
| Native: القيادة السريعة | تقطيع بسبب انتظار الخامات | لا تنتظر أكثر من 0.1 ثانية |
| Native: كروت 12 غيغابايت | تُفرغ الخامات مبكرًا | تبقى جاهزة أكثر |

## 1. المحرك السابق: Sunline Engine 4.0

يُبنى المحرك من مصدره المفتوح، ثم نضيف إليه تعديلاتنا في ملف واحد: [sunline-engine.patch](patches/sunline-engine.patch) (الإصدار v3b، ‏42 ملفًا).

### تعديلاتنا على المحرك

| التعديل | ماذا يفعل | أين |
|---|---|---|
| الشيدرز قبل اللعبة | تبقى نافذة اللعبة مخفية حتى تجهز الشيدرز، ويظهر التقدّم داخل Sunline | `lifecycle.rs` ‏`host.rs` ‏`make.rs` |
| تشغيل اللعبة المعرّبة | يقبل المحرك ملف التشغيل الذي عدّله التعريب، أيًا كان إصدار التعريب | `prepare.rs` |
| قوائم المحرك بالعربية | قائمة F10 ولوحة F9 والتنبيهات بالعربية ومن اليمين إلى اليسار، بأكثر من 900 نص وخط عربي مدمج | `larp-overlay` |
| L1 وR1 بالعربية | كل زر ينتقل إلى التبويب الذي في جهته | `gameinput.rs` |
| تفريغ الرام | عند انخفاض الرام يعيد إلى ويندوز ما لا تستخدمه اللعبة، بالتدريج ودون حذف محتواه. له مفتاح إيقاف | `ramtrim.rs` |
| رسائل أوضح | رسائل الأخطاء تذكر Sunline وما على اللاعب فعله | `host.rs` ‏`shader_replace.rs` |
| الشكل | شعار Sunline وألوانه في كل قوائم المحرك | `widgets.rs` ‏`layout.rs` |
| سطر الأداء | F9 سطر صغير بألوان Sunline في أعلى يسار الشاشة، يختار اللاعب أرقامه. واللوحة الأصلية تعود من Sunline | `larp-overlay/line.rs` |
| Native بالعربية | نافذة تجهيز الشيدرز وقوائم Native باسم Sunline وبالعربية، ويقبل اللعبة المعرّبة | `waiting.rs` ‏`panels/mod.rs` ‏`game/main.rs` |

### كيف يشغّله Sunline

| الإعداد | السبب |
|---|---|
| الطابور الثاني للحسابات متوقف | كان يوقف كرت RTX 4070 Ti عند دخول العالم |
| الدقة تُرسل عند التشغيل | كان المحرك يتجاهل الدقة المختارة ويعمل بدقة اللعبة المحفوظة |
| DLSS 2x جاهز من البداية على RTX 40 و50 | تشغّله وتوقفه من F10 دون إعادة تشغيل |
| MFG Unlocker يعمل وحده عند الحاجة | لتوليد الإطارات على RTX 20 و30، ولأكثر من 2x على RTX 40 |
| إصلاح البحر على كروت AMD | كانت تظهر مربعات سوداء حول اللاعب. له مفتاح في صفحة الرسوم |
| ملفات DLSS وStreamline التي بُني عليها المحرك | الإصدارات الأقدم كانت توقف الكرت عند بدء DLSS |

### ما جاء مع المحرك الأحدث (البناء 31)

انتقلنا إلى أحدث نسخة من مطوّري المحرك (1.1.6 التجريبية الأولى). هذه إصلاحاتهم، والأرقام من أجهزتهم.

| | قبل | الآن |
|---|---|---|
| ذاكرة الكرت مع تتبع الأشعة على NVIDIA | نسخة إضافية من أطراف المثلثات | يقرأها من التعريف مباشرة: أقل بنحو 0.26 غيغابايت في 4K |
| جهاز USB أو بلوتوث لا يستجيب | قد يوقف اللعبة أثناء التحميل | يتخطاه بعد 4 ثوانٍ |
| عطل بعد نحو 12 ثانية من البداية | تطلب اللعبة ذاكرة قبل تجهيزها | تنتظر حتى تجهز |
| الشيدرز التي تخطاها التشغيل لقلة الذاكرة | قد تتوقف اللعبة لحظة عند الحاجة إليها | تُحمَّل في الخلفية أثناء اللعب |
| فك الصوت | حمل أعلى على المعالج | أخف |
| سهم الماوس في عجلة الأسلحة | لا يظهر | يظهر، وتختار به السلاح |
| كروت AMD | تأخير أعلى | خيار AMD Anti-Lag 2 |
| MFG Unlocker | 1.7.3 | 1.8.1 |

**Native (تجريبي، مطفأ):** طريقة رسم أخرى من المحرك نفسه، تشغّلها من الرسوم والأداء. تحتاج إلى RTX أو RX 9000 وويندوز 10 22H2 أو أحدث، وتستهلك من ذاكرة الكرت نحو نصف غيغابايت أكثر. لها شيدرز خاصة بها في مجلد مستقل، ويأخذ Sunline نسخة من حفظك قبل أول تشغيل لها. يقول مطوّروها إن بعض كروت NVIDIA تتوقف معها بعد 20 إلى 50 دقيقة. الأونلاين يبقى على الطريقة العادية.

### ما جاء مع محرك البناء 29

هذه إصلاحات مطوّري المحرك، والأرقام من أجهزتهم.

| | قبل | الآن |
|---|---|---|
| الخامات أثناء القيادة السريعة | تتأخر أكثر | تأخير أقل بنحو 30% داخل المدينة و22% على السرعة العالية |
| انتظام الإطارات | تأخير بسيط يزحزح ما بعده | موعد ثابت لكل إطار |
| امتلاء ذاكرة الكرت | قد ينقل ويندوز بيانات مهمة إلى الرام (47 إطارًا) | تبقى في الكرت (61 إطارًا) |
| حد الإطارات الأصلي | 30 | 60 |
| حدة الخامات مع DLSS وFSR | مغبشة | عادت إلى حدتها الأصلية |
| ظلال المصابيح | مربعات غامقة | أُصلحت |
| أنوار السيارات على الطريق | حلقات متداخلة | أُصلحت |
| توليد الإطارات بـFSR | تشويش عند مؤخرة السيارة وأطراف الشاشة | أُصلح |
| مسافة الرؤية المحفوظة | تعود إلى 100% حتى تُفتح F10 | تعمل من البداية |
| يد DualSense | دعم أقل | الأزرار المقاومة والاهتزاز والإضاءة والسماعة، بالسلك والبلوتوث |

## 2. المشغّل: Sunline

### البناء 31

- **اختيار المحرك:** بطاقة «المحرك» في الرسوم والأداء وفي الإعدادات. 5.0 هو الرئيسي، و4.0 باقٍ.
- **خيارات كل محرك:** تعرض صفحة الرسوم ما يدعمه المحرك المختار فقط.
- **مفتاح Native** في الرسوم والأداء: يظهر على الكروت التي يعمل عليها فقط، ومطفأ حتى تشغّله.
- **AMD Anti-Lag 2** لكروت AMD.
- **صفحة الشيدرز:** ترى حجم شيدرز Native وتحذفها وحدها.

### البناء 30

**جديد**

- **صفحة «التخزين»:** العب بحفظك من مشغّل آخر في جهازك، وأكمل منه في أي البرنامجين.
- **سؤال قبل اللعب:** إذا لعبت في البرنامجين كلٌّ على حدة، يسألك Sunline من أين تكمل قبل أن تبدأ اللعبة.
- **«ارجع إلى وقت سابق»:** يحفظ Sunline تقدّمك وحده قبل كل تغيير، وتختار الوقت الذي ترجع إليه.
- **إصلاح ملف تشغيل اللعبة (EXE):** يبحث عن الأصلي في جهازك ويعيده بضغطة واحدة.
- **اللهجتان السعودية والمصرية:** زر يفحص ملفات اللهجة، وزر يزيلها.
- **تبديل النسخة بلا خطوات:** افتح `NewSunline.exe` فيأخذ مكان القديم، وينتقل القديم إلى `old files`.

**إصلاحات**

| | قبل | الآن |
|---|---|---|
| الرجوع إلى نسخة احتياطية | يبقى الحفظ الأحدث، فتفتحه اللعبة بدل النسخة | تفتح اللعبة النسخة التي اخترتها |
| أول تشغيل بعد التحديث | يبقى Sunline يعمل باسم ملف لم يعد موجودًا، وقد يتعطل الأونلاين عبر Steam | يعيد تشغيل نفسه باسمه |
| اللهجة المختارة وهي غير منزّلة | سطر خطأ في السجل عند كل تشغيل | تبدأ اللعبة بدونها |

### البناء 29

| | قبل | الآن |
|---|---|---|
| النسخ الاحتياطي | لا يشمل حفظ المحرك الحالي | يشمله، ويأخذ نسخة قبل أول تشغيل لمحرك جديد |
| إعدادات F10 | إعادة خيار إلى قيمته الأصلية تُلغى عند التشغيل التالي | تبقى كما اخترتها |
| تثبيت التعريب وإزالته | يفشل، وتظهر رسالة المساحة العامة | يستخدم إصدارًا يعمل، ويعرض السبب الحقيقي |
| زر التحديث | تتحرك الأزرار تحت الماوس | ثابتة في مكانها |
| Ray Reconstruction وXeSS | يظهران وملفاتهما غير موجودة | يظهران عند وجودها فقط |

**خيارات جديدة:** حدة الخامات، وترشيح 16x، وتنعيم ظلال المصابيح، والانعكاسات بكامل التفاصيل، وسماعة اليد، ومنظور الشخص الأول في المركبات ومفتاحه.

### البناء 28 وما قبله

**تطويرات**

- **الشكل:** واجهة جديدة بقائمة جانبية وأيقونات وخط عربي أوضح، بالعربية والإنجليزية.
- **الرسوم والأداء:** أوضاع جاهزة، ووضع مقترح لجهازك، وكل إعدادات المحرك مع بحث، وDLSS 5.
- **الأونلاين:** استضافة وانضمام وسيرفرات عامة، وكود Steam لا يحتاج إلى فتح منفذ، وحفظ مستقل للأونلاين.
- **المودات والغش:** لكل مود مفتاح وخيارات، و18 مفتاح غش وثلاثة أوضاع جاهزة.
- **التعريب:** الفصحى واللهجتان السعودية والمصرية.
- **فحص ملفات اللعبة:** 81 ملفًا، مع إصلاح التالف من نسخة أخرى من لعبتك.
- **التحديث من داخل التطبيق:** يتحقق من الملف قبل استخدامه، ويعيد الملفات القديمة إذا تعذّر.

**إصلاحات**

| | قبل | الآن |
|---|---|---|
| بعد التحديث | لا يفتح Sunline وحده بسبب خطأ من ويندوز | يفتح وحده |
| التحديث في مجلد اسمه عربي | يفشل | يعمل |
| ملف Steam أثناء التحديث | يكون مستخدمًا فيوقف التحديث | يُبدَّل دون توقف |
| أوضاع الرسوم الجاهزة | ملف قديم من F10 يلغيها | يُقرأ الملف الأحدث فقط |
| لاعب جديد مع التعريب | تقف اللعبة على شاشة فارغة أول مرة | تبدأ طبيعيًا |
| ملف تشغيل معدّل | تتوقف اللعبة برسالة غير مفهومة | يخبرك Sunline قبل التشغيل |
| يد التحكم في الأونلاين عبر Steam | يأخذها Steam من اللعبة | تبقى مع اللعبة |
| أسماء السيرفرات العربية | تظهر معكوسة | صحيحة |
| مفتاح الشرطة في الغش | لا يعمل عند التشغيل | يعمل |

## 3. المودات والأونلاين

نبنيها من مصادرها، وتعديلاتنا على كل واحد في مجلده داخل [mods-source](mods-source).

| | تعديلاتنا |
|---|---|
| تبديل الشخصية (Alpha 2.5.1) | يعمل مع اللعبة المعرّبة، وقائمة F5 بألوان Sunline |
| قائمة الغش (F4، من Kerosene 0.15.6) | عربية كاملة بأكثر من 7,000 نص، وتُفتح من اليد بـL1+R1+L3+R3، وأوامر الفلوس تعمل مع التعريب |
| الأونلاين (VI:MP 0.3.9) | غرفة انتظار تعرض من دخل، وإعدادات للمستضيف (عدد الناس والسيارات، وهل هي مشتركة، والخريطة المكشوفة)، ولا تُرسل السجلات إلى السيرفر |
| صوت ماندي | تجهيزه يعمل على اللعبة المعرّبة، ومجلد اللعبة لا يتغير |
| عدّاد السرعة | خيار الدفع (N2O) متوقف في البداية |
| اتساع الكاميرا | مود من Sunline: من x0.9 إلى x1.7 في الشخص الثالث |

</div>

---

# English

Up to build 31, 31 December 2026.

## The main engine: Sunline Engine 5.0

New in build 31. It is built from its open source (release 1.1.0 of its makers), and our changes go on top in one file: [sunline-engine-5.patch](patches/sunline-engine-5.patch). Both engines are in one folder with the same saves, settings and mods, and each has its own shaders.

| Change | What it does | Where |
|---|---|---|
| Shaders before the game | The game's window stays hidden until its shaders are ready, and Sunline shows how far they are | `lifecycle.rs` `host.rs` `make.rs` |
| The translated game | The engine, and its Native, take the EXE the Arabic translation changed, and the engine's guards against crashes work with it as with the original | `prepare.rs` `native.rs` |
| The engine's panels in Arabic | F10, F9, the notices and Native's windows in Arabic, right to left: about 2,000 texts and an Arabic font inside | `overlay/lang.rs` `overlay/canvas.rs` `panels/paint.rs` |
| RAM drain | When RAM runs low, what the game does not use goes back to Windows, a little at a time. It has an off switch | `sunline_ram.rs` |
| The F7 key | Left to the achievements menu while that mod is on, so it does not turn first person on as well | `gameinput.rs` |
| Name and look | Sunline's logo, its icon and the engine's name in all its panels and messages | `tequila_ui.rs` `exe_icon.rs` |
| The performance line | F9 is one small line in Sunline's colours in the top left corner, with the figures the player chose. The original panel comes back from Sunline | `overlay/minibar.rs` `overlay/perf.rs` |

Sunline starts it as it starts 4.0: the second compute queue off, the resolution given at the start, MFG Unlocker when it is needed, and the sea fix on AMD cards. Native has its switch, and where it cannot start the engine goes on the usual way by itself.

### What came with 1.1.0

Fixes of the engine's makers, and the numbers are from their PCs.

| | Before | Now |
|---|---|---|
| Saving above 30 FPS | Could give up before it found room in memory | Waits as long at any frame rate |
| Dots in leaves, hair and shadows | Eight patterns over and over, so they stayed in the picture | 64 patterns, so DLSS smooths them out |
| Street lamps at night | Lit the ground up to 60 m away | Up to 850 m |
| Waves in shallow water | Too fast above 30 FPS | At their right speed |
| A loop the card might never finish | Possible | Guarded |
| The camera behind the player | The game's own angle only | 70 to 120 degrees, in Sunline or F10 |
| The keys F3, F5, F6, F7 and F8 | Fixed | Changed or turned off in F10 |
| Native: driving fast | Stutter from waiting for textures | No wait longer than 0.1 s |
| Native: 12 GB cards | Textures dropped early | More of them stay ready |

## 1. The engine before it: Sunline Engine 4.0

The engine is built from its open source with our changes in one file: [sunline-engine.patch](patches/sunline-engine.patch) (version v3b, 42 files).

### Our changes to the engine

| Change | What it does | Where |
|---|---|---|
| Shaders before the game | The game's window stays hidden until the shaders are ready, with the progress in Sunline | `lifecycle.rs` `host.rs` `make.rs` |
| The game with the Arabic translation | The engine takes the EXE the translation changed, whatever the translation's version | `prepare.rs` |
| The engine's menus in Arabic | The F10 menu, the F9 panel and the notices in Arabic, right to left: more than 900 texts, with an Arabic font inside | `larp-overlay` |
| L1 and R1 in Arabic | Each goes to the tab on its own side | `gameinput.rs` |
| RAM drain | When RAM runs low, what the game does not use goes back to Windows, a little at a time and with nothing lost. It has an off switch | `ramtrim.rs` |
| Clearer messages | Error messages name Sunline and say what to do | `host.rs` `shader_replace.rs` |
| The look | Sunline's mark and colours in every engine menu | `widgets.rs` `layout.rs` |
| The performance line | F9 is one small line in Sunline's colours in the top left corner, with the figures the player chose. The original panel comes back from Sunline | `larp-overlay/line.rs` |
| Native in Arabic | Native's shader window and its menus under Sunline's name and in Arabic, and it takes the translated game | `waiting.rs` `panels/mod.rs` `game/main.rs` |

### How Sunline starts it

| Setting | Why |
|---|---|
| The second compute queue is off | It stopped an RTX 4070 Ti as the world started |
| The resolution is given at the start | The engine ignored the size chosen and ran at the game's saved one |
| DLSS 2x is ready from the start on RTX 40 and 50 | It goes on and off in F10 with no restart |
| MFG Unlocker comes on by itself when needed | For frame generation on RTX 20 and 30, and above 2x on RTX 40 |
| The sea fix on AMD cards | Black blocks showed around the player. It has a switch on the Graphics page |
| The DLSS and Streamline files the engine is made for | Older ones stopped the card once DLSS started |

### What came with the newer engine (build 31)

The newest one of the engine's makers (1.1.6, their first beta of it). These are their fixes, and the numbers are from their PCs.

| | Before | Now |
|---|---|---|
| Card memory with ray tracing on NVIDIA | A copy of the triangles' corners | Read from the driver: about 0.26 GB less at 4K |
| A USB or Bluetooth device that does not answer | Could stop the game while it loads | Skipped after 4 seconds |
| A crash about 12 seconds after the start | The game asked for memory before it was set up | It waits for it |
| Shaders skipped at the start for lack of memory | The game could stop for a moment when it needed one | Loaded in the background while you play |
| Decoding sound | More work for the processor | Lighter |
| The mouse on the weapon wheel | No arrow | An arrow, and it picks the weapon |
| AMD cards | More delay | AMD Anti-Lag 2 as an option |
| MFG Unlocker | 1.7.3 | 1.8.1 |

**Native (a trial, off):** another way of drawing in the same engine, turned on under Graphics. It needs an RTX or RX 9000 card and Windows 10 22H2 or newer, and takes about half a gigabyte more of the card's memory. Its shaders are its own, in a folder of their own, and Sunline backs up your saves before its first start. Its makers say that some NVIDIA cards stop with it after 20 to 50 minutes. Online stays on the usual way.

### What came with the engine of build 29

These are its makers' fixes, and the numbers are from their PCs.

| | Before | Now |
|---|---|---|
| Textures when driving fast | Later | About 30% less late downtown and 22% at high speed |
| Frame pacing | A small delay moved every frame after it | A fixed time for each frame |
| A full graphics card | Windows could move important data to RAM (47 fps) | It stays on the card (61 fps) |
| Default frame limit | 30 | 60 |
| Texture sharpness with DLSS and FSR | Blurred | Back to its own sharpness |
| Lamp shadows | Dark squares | Fixed |
| Headlights on the road | Rings | Fixed |
| FSR frame generation | Smearing behind the car and at the screen's edges | Fixed |
| Saved draw distance | Back to 100% until F10 was opened | Works from the start |
| DualSense | Less support | Adaptive triggers, vibration, light and speaker, by cable and Bluetooth |

## 2. The launcher: Sunline

### Build 31

- **Choosing the engine:** the Engine card under Graphics and in Settings. 5.0 is the main one, and 4.0 stays.
- **Each engine's options:** the Graphics page shows only what the chosen engine has.
- **A switch for Native** on the Graphics page: shown only on cards it runs on, and off until you turn it on.
- **AMD Anti-Lag 2** for AMD cards.
- **The shaders page:** shows how much Native's shaders take, and deletes them alone.

### Build 30

**New**

- **The Saves page:** play with your saves from another launcher on your PC, and go on in either program.
- **A question before the game:** when you played in both programs apart from each other, Sunline asks where to go on from.
- **Go back to an earlier time:** Sunline keeps your progress by itself before every change, and you choose the time.
- **Repair the game's EXE:** looks for the original on your PC and puts it back in one press.
- **Saudi and Egyptian dialects:** a button that checks the dialect's files, and one that removes them.
- **A new build with no steps:** open `NewSunline.exe` and it takes the old one's place; the old one goes into `old files`.

**Fixed**

| | Before | Now |
|---|---|---|
| Going back to a backup | The newer saves stayed, and the game opened them instead | The game opens the one you chose |
| The first run after an update | Sunline ran under a file name that was gone, and online through Steam could fail | It starts itself again under its own name |
| A dialect chosen but not downloaded | An error line in the log at every start | The game starts without it |

### Build 29

| | Before | Now |
|---|---|---|
| Backups | Without the present engine's saves | With them, and one before a new engine's first start |
| F10 settings | An option put back to its original value was undone at the next start | It stays as you chose |
| Installing and removing the Arabic translation | Failed with a general message about space | Takes a version that works, and shows the real reason |
| The update button | The buttons moved under the mouse | They stay in place |
| Ray Reconstruction and XeSS | Shown without their files | Shown only when their files are there |

**New options:** texture sharpness, 16x filtering, smoother lamp shadows, reflections in full detail, the controller's speaker, and first person in vehicles with its key.

### Build 28 and before

**Developed**

- **The look:** a new interface with a side bar, icons and a clearer Arabic font, in Arabic and English.
- **Graphics:** presets, one suggested for your PC, every engine setting with a search, and DLSS 5.
- **Online:** host, join and public servers, a Steam code that needs no open port, and saves of their own.
- **Mods and cheats:** a switch and options for each mod, 18 cheat switches and three ready sets.
- **Arabic:** Modern Standard Arabic, and the Saudi and Egyptian dialects.
- **The game's files:** 81 files checked, and damaged ones repaired from another copy of your game.
- **Updating from inside the app:** the file is checked before it is used, and the old files are put back if it fails.

**Fixed**

| | Before | Now |
|---|---|---|
| After an update | Sunline did not open by itself because of a Windows error | It opens by itself |
| Updating in a folder with an Arabic name | Failed | Works |
| Steam's file during an update | In use, so the update stopped | Replaced without stopping |
| Graphics presets | An older F10 file undid them | Only the newer file is read |
| A new player with the Arabic translation | The game held on an empty screen the first time | It starts normally |
| A changed game EXE | The game stopped with an unclear message | Sunline says so before the start |
| Controllers online through Steam | Steam took them from the game | They stay with the game |
| Arabic server names | Shown reversed | The right way round |
| The police cheat switch | Did not come on at the start | It does |

## 3. Mods and online

They are built from their sources, and our changes to each are in its folder in [mods-source](mods-source).

| | Our changes |
|---|---|
| Protagonist Swap (Alpha 2.5.1) | Works with the translated game, with its F5 menu in Sunline's colours |
| The cheats menu (F4, from Kerosene 0.15.6) | All in Arabic, more than 7,000 texts; opens on a controller with L1+R1+L3+R3; the money cheats work with the translation |
| Online (VI:MP 0.3.9) | A lobby that shows who is in, settings for the host (how many people and cars, whether they are shared, the whole map open), and no logs sent to the server |
| Mandy's voice | Prepared on the translated game too, and the game folder is not changed |
| The speedometer | Its push (N2O) is off at first |
| Camera width | Sunline's own mod: x0.9 to x1.7 in third person |
