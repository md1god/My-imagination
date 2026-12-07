# Docker smoke test — My-imagination

يحتوي هذا المستودع على اختبار Docker يدوي فقط للتحقق من أن صورة Rust تُبنى وأن دورة offline تستطيع تحميل الحالة وكتابتها.

## التشغيل

من GitHub Actions افتح **Docker Offline Smoke Test** ثم اختر **Run workflow**.

لا يقرأ هذا الاختبار أسرار API، ولا يتصل بالإنترنت من داخل الحاوية، ولا يشغّل مزود نموذج. وهو ليس مسار التشغيل البحثي المجدول.

## التشغيل البحثي المجدول

التشغيل البحثي الحي يتم من خلال GitHub Actions في مستودع `md1god/MD-automation`، حيث توجد أسرار OpenCode الحالية. ذلك الـ runner يسحب `md1god/My-imagination` ويبنيه ويشغّل دورة واحدة باستخدام OpenCode CLI المجاني، ثم يحفظ الذاكرة في `MD-automation/md1_imagination_state/organism/`.

- لا تُضاف أسرار جديدة إلى `My-imagination`.
- لا يُستخدم Anthropic.
- لا يُستخدم Ollama أو نموذج محلي.
- إن توفر مفتاح OpenRouter مسبقًا في مستودع التشغيل، يستخدمه OpenCode لموديل `:free` بسعر إدخال وإخراج صفر؛ وتبقى أدوات البحث والجلب داخل OpenCode.
- لا يوجد خادم VPS أو خدمة دائمة؛ يعمل البرنامج داخل GitHub Actions ثم يتوقف.

## لماذا الذاكرة في مستودع الأتمتة؟

رمز `GITHUB_TOKEN` الذي يصدره GitHub Actions يكتب افتراضيًا في المستودع الذي يعمل فيه الـ workflow. لذلك يحفظ الـ runner حالة هذا المشروع في `MD-automation` بدل طلب PAT أو إضافة سر آخر إلى المستودع الهدف.
