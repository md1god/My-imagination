# MD1RoBoTs-99 — My-imagination

**إطار بحث واكتشاف ذاتي التشغيل مبني بـ Rust.** يختار سؤالًا، يصوغ فرضية قابلة للتفنيد، يبحث عن الأدلة والأدلة المضادة، يراجع حدود ما وجده، ويحفظ سجلًا مستمرًا قابلًا للتدقيق.

> هذا نظام استقلالية تشغيلية محدودة، وليس ادعاءً بإثبات الوعي أو التجربة الشعورية. كما أن 99 دورًا منطقيًا لا تعني تشغيل 99 نموذجًا مستقلًا.

## البنية الحالية

- **33 مجلسًا × 3 أدوار = 99 دورًا منطقيًا** (Explorer / Analyst / Verifier).
- **Rust runtime** ينفذ دورة بحث واحدة أو عددًا محدودًا من الدورات.
- **ذاكرة تشغيلية**: `organism/state.json` و`organism/episodes.jsonl`.
- **ذاكرة معرفية append-only**: `organism/knowledge.jsonl`، مع مصادر وأدلة ودرجة ثقة وحالة تحقق وروابط وتناقضات. الاسترجاع معجمي ويطابق أيضًا اسم/رابط المصدر، لا الادعاء والاقتباس فقط؛ هذا تحسين للاستدعاء بالمصدر وليس فهمًا دلاليًا.
- **بوابة أدلة (تحقق مصدر/نص)**: لا تقبل رابطًا من كلام النموذج وحده. يجب أن يأتي الرابط من حدث بحث مكتمل، وأن يأتي الاقتباس من نص صفحة جرى جلبها ويطابقه حرفيًا بعد تطبيع المسافات (24 حرفًا على الأقل). هذا يثبت provenance للاقتباس، وليس حقيقة الادعاء.
- **فصل دعم الادعاء عن الاقتباس**: يسجل `verified_sources` و`independent_publishers` و`claim_supported_quotes`؛ دعم الادعاء الحالي مطابقة معجمية محافظة (heuristic) وليست استدلالًا دلاليًا كاملًا.
- **تشغيل وكلاء فعلي محدود**: أمر `agents run [n] [goal]` يضع حتى 99 مهمة في طابور bounded ويشغلها عبر عمال متوازيين (الافتراضي 8، قابل للضبط بـ`MD1_MAX_PARALLEL_AGENTS`)، مع سياق prompt مستقل وسجل مرتب `organism/agent_runs.jsonl`. بدون مفاتيح يعمل offline. هذا مؤشر وظيفي فقط وليس وعيًا/تجربة شعورية. يسجل تشخيص الرفض أعداد الروابط غير الصالحة، والروابط غير الموجودة في نتائج البحث، والصفحات غير المجلوبة، والاقتباسات القصيرة أو غير المطابقة دون حفظ النص المرفوض.
- **إلغاء وإعادة محاولة واعية بالموارد**: `MD1_AGENT_TIMEOUT_SECS` يوقف أخذ مهام جديدة عند انتهاء المهلة، و`CancellationToken` يسمح بإلغاء العامل بين الاستدعاءات. `MD1_AGENT_MAX_RETRIES` (0..2) يعيد فقط أخطاء timeout/429/5xx/النقل العابرة؛ لا يعيد أخطاء المصادقة أو الميزانية أو الإدخال. عند تمييز حصة يومية مستنفدة، يسجل العامل `budget_exhausted` برسالة ثابتة منقّحة، ويُلغى العمل المنتظر مع سبب واضح؛ لا يمكن إيقاف استدعاء مزود جارٍ قسرًا.
- **اختبارات فشل موسعة**: تختبر الوحدة 429 و500/502 وtimeout وفشل النقل كأخطاء عابرة، وتختبر رفض إعادة المحاولة للمصادقة/الإدخال/الميزانية، وحدّ المحاولات والإلغاء.
- **قياس زمن الوكلاء**: يسجل كل تشغيل `duration_ms`، ويسجل الملخص `elapsed_ms` و`agents_per_minute` ومتوسط/أقصى زمن وكيل. هذه قياسات تشغيلية للتجربة اللاحقة على الحصص، وليست benchmark حيًا بحد ذاتها.
- **قياس أدوات الويب**: يسجل محاولات البحث والجلب والعمليات المكتملة والنتائج وأخطاء الأدوات المصنفة؛ محاولة فاشلة لا تصبح مصدرًا أو دليلًا.
- **التفنيد والتفسيرات البديلة**: تُسجل منفصلة عن الأدلة المؤيدة.
- **Global Workspace**: منافسة salience بين الهدف والأسئلة المفتوحة والادعاءات غير المحسومة والتناقضات، ثم تركيز واحد وبث منطقي محدود للمجالس، محفوظ في `organism/workspace.jsonl`.
- **مؤشرات وظيفية (`organism bench`)**: تقرير دون اتصال يجمع مدى/زمن البث، أثر إزالة مدخل الذاكرة من المنافسة الحتمية، نجاح استرجاع سؤال مفتوح، ومعايرة Brier من سجل التنبؤات، في `organism/functional_benchmark.json`. لكل مؤشر صف في جدول `indicators` يحمل النظريّة المستوحاة، والتوقع المُعلَن مسبقًا، والقيمة المرصودة، وحكمًا صريحًا `pass`/`fail`/`undefined` (المجهول عند غياب المقام لا يُعدّ نجاحًا). مؤشرات تشغيلية فقط، ليست دليل وعي أو تجربة شعورية. للفحص السريع لحالة الملفات المستمرة استخدم `organism health` (يتحقق من تحميل الحالة والذاكرة والself-model وسجل التنبؤات ومساحة العمل، ويخرج برمز غير صفري عند فشل أي مكوّن).
- **Performance self-model**: قياس البحث والجلب والاقتباسات والرموز ومعدلات النجاح والأخطاء الفعلية، مع snapshot ونسخة استرداد في `organism/self_model.json` و`.bak`. لا يرفع الفضول أو الثقة تلقائيًا. ويفصل بين ثقة النتيجة بعد فحص الأدلة واحتمال التنبؤ قبل الدورة. سجل `organism/predictions.jsonl` يحتفظ بتوقع احتمال قبول اقتباس واحد على الأقل قبل البحث والنتيجة المرصودة بعده، ويعرض Brier score مقارنة بخط أساس ثابت 0.5؛ هذا قياس تنبؤ تشغيلي محدود، وليس قياسًا لصحة الادعاء أو الوعي.
- **تجارب مسجلة مسبقًا**: مقارنة baseline/candidate بنموذجين مجانيين عبر تعيين عشوائي لكل دورة، مع سجل JSONL مستقل وتحليل Fisher exact ثنائي الطرف؛ العينة أقل من 5 لكل مجموعة تعطي "غير حاسم". لا تُعدّل الشيفرة أو الأوزان.
- **وكيل ذاتي الخطوات داخل حدود آمنة**: `safe-agent run [goal]`. يسمح فقط بأدوات حساب/ذاكرة مؤقتة محدودة؛ يرفض shell/filesystem/network/send/publish/payment/self-modification/weight_update، يطلب الموافقة للحالات الحساسة، يفرض حدود الخطوات/الأدوات/الذاكرة/الوقت/المخرجات، يسجل كل فعل، ويعيد rollback الداخلي. أمر `safe-agent run` الحالي يشغّل demo محليًا محددًا، لا نموذجًا خارجيًا ولا تدريبًا ولا وعيًا.
- **تدريب LoRA وتقييم محدود**: `training/train_lora_eval.py`. يتحقق من base model مرخّص Apache-2.0 وrevision مثبتة، checkpoint جديد بلا overwrite، بيانات مرخّصة source-disjoint + provenance + secrets/PII scan، وفحص held-out + independently authored Arabic + English + accuracy + hallucination + safety + privacy + injection + perturbation. يقارن baseline/adapted تحت نفس الشروط، bootstrap 95% CIs، no safety regression، checkpoint SHA-256، rollback `disable_adapter` + original immutable checkpoint، resource caps، no paid fallback. `adoption=false`, `human_approval_required=true`. الاختبارات الخالصة لا تعني GPU run؛ لا يُدّعى اعتماد checkpoint.
- **بوابة تطور وrollback**: `evolve candidate-check` ينسخ المرشح إلى artifact rollback، ويشغل `cargo fmt` و`cargo test --locked --offline` بعد إزالة مفاتيح المزود، ثم يستعيد المرشح تلقائيًا عند الفشل. لا يروج أي شيء إلى `main`. يرفض أي مرشح داخل الـcheckout النشط (بما فيه المسارات النسبية)، ويتخطى الروابط الرمزية عند النسخ حتى لا يهرب الـsnapshot خارج المرشح، ويكتب `manifest-*.json` صريحًا بـ`promoted=false` و`requires_human_approval=true`.
- **تحقق دلالي (مربوط بدورة الاكتشاف)**: بعد مطابقة الاقتباس وقبل الحفظ، تطلب الدورة أحكام `entails/contradicts/unclear` (بحد أقصى 4 مصادر موثقة) من نموذج المدقق، وتجمعها `semantic_verifier` مع حفظ الخلاف واشتراط مصدرين موثقين من ناشرين مستقلين لحالة `supported` الداخلية. البوابة تخفّض النتيجة فقط (`contradicted` ← `inconclusive`، و`disputed` بسقف ثقة 0.55) ولا ترفع نتيجة أبدًا. الحكم مستقل فعلًا فقط عند ضبط `MD1_VERIFIER_MODEL` على نموذج مختلف؛ بدونه يعاد استخدام نموذج الدورة ويُوثَّق ذلك في `rationale`. الإجماع ليس برهانًا. يمكن إيقافه بـ`MD1_SEMANTIC_VERIFICATION=0`. يتلقى المدقق أيضًا سياق صفحة محيطيًا محدودًا (±240 حرفًا حول الاقتباس في النص المُطبّع) بعد التحقق أن السياق يحتوي الاقتباس الأساسي؛ وعند غياب سياق مكتمل يُفضَّل حكم `unclear`.
- **مولّد مرشحين داخل sandbox**: `evolve candidate-generate` يطلب proposal/diff غير موثوق من المزود ويحفظه خارج checkout الحالي كـ`proposal.json` و`candidate.patch`، لكنه لا يطبق patch ولا ينفذ الكود. يمر المرشح المنفصل لاحقًا عبر `candidate-check`.
- **سجل مقترحات المهارات**: `evolve skill-propose <name> <summary>` يسجل مقترحًا مُرقم الإصدار في `organism/skill_proposals.jsonl` بحالة `proposed` و`applied=false` دائمًا، و`evolve skill-list` يعرضه. لا يُنشئ أي مهارة ولا يعدّل `CORE_SKILLS.md`؛ الاعتماد قرار بشري لاحق.

## مزود النماذج — مجاني أولًا

لا يستخدم المشروع Anthropic، ولا يتطلب Ollama أو نموذجًا محليًا أو خادمًا دائمًا.

1. **OpenCode CLI 2.x** هو المسار الأساسي. يستعلم البرنامج عن كتالوج النماذج ويختار نموذجًا مؤكدًا أن سعر الإدخال والإخراج فيه صفر. يستخدم البحث مزوّد TinyFish المدمج بوضع keyless، دون `TINYFISH_API_KEY`، ثم يجلب الصفحات عبر `webfetch`. لكل طلب مجلد مؤقت خارج المستودع يحوي ملف `opencode.json` وتعريف وكيل `research` بنمط `primary`، مع HOME وXDG مؤقتين؛ يسمح له فقط بالبحث والجلب، ويُحذف المجلد بعد انتهاء CLI.
   يمرر runner مفاتيح OpenCode وOpenRouter الموجودة أصلًا إلى CLI عند توافرها؛ وتُستخدم نماذج OpenRouter عبر موفر OpenCode الأصلي، مع إبقاء TinyFish للبحث وأداة webfetch للجلب.
2. **OpenRouter** موفر نماذج اختياري داخل OpenCode CLI عندما يكون مفتاحه موجودًا بالفعل في مستودع التشغيل. لا يختار البرنامج إلا نماذج معرّفها ينتهي بـ `:free`، وسعر الإدخال والإخراج فيها صفر، وتدعم النص وسياقًا لا يقل عن 32 ألف token. تُفضّل هذه النماذج عند توافرها، وإلا تُستخدم نماذج OpenCode المجانية ذات اللاحقة `-free`. لا يُختار نموذج مدفوع.
3. **دون أي مزود متاح**: يعمل النظام في وضع offline، ويسجل أن البحث الخارجي لم يحدث. لا يختلق مصادر أو نتائج.

مفتاح `OPENCODE_API_KEY` الموجود في مستودع التشغيل يُستخدم لمصادقة OpenCode CLI وقراءة كتالوج الأسعار؛ ومفتاح OpenRouter، إن وجد، يمرر إلى موفر OpenRouter داخل CLI. لا يحتاج TinyFish إلى مفتاح بحث منفصل في وضع keyless. وقد تخضع النماذج المجانية لحدود استخدام أو توافر تتغير بمرور الوقت. لا يضمن المشروع توافر نموذج مجاني في كل تشغيل.

### المتغيرات

| المتغير | الغرض |
|---|---|
| `MD1_PROVIDER` | `opencode-cli` أو `openrouter` أو `offline` |
| `OPENCODE_API_KEY` | مفتاح OpenCode الموجود مسبقًا في مستودع التشغيل لمصادقة CLI وكتالوج النموذج |
| `OPENROUTER_API_KEY` | المفتاح الموجود مسبقًا؛ يستخدمه OpenCode لاختيار نماذج `:free` ذات سعر صفر |
| `MD1_MODEL` | معرّف كامل لنموذج مجاني مثل `openrouter/vendor/model:free`؛ الافتراضي `auto-free` |
| `MD1_MAX_TOKENS` | حد خرج النموذج؛ الافتراضي 4096 |
| `MD1_TIMEOUT_SECS` | مهلة تنفيذ CLI؛ الافتراضي 150 ثانية |
| `MD1_MAX_CALLS_PER_CYCLE` | عدد استدعاءات النموذج؛ الافتراضي 1 |
| `MD1_MAX_SEARCHES_PER_CYCLE` | حد البحث والجلب؛ الافتراضي 3 |
| `MD1_DAILY_TOKEN_BUDGET` | ميزانية رموز يومية؛ الافتراضي 12000، والصفر يعطل السحابة |
| `MD1_MAX_PARALLEL_AGENTS` | عدد عمال `agents run`؛ الافتراضي 8، والحد 99 |
| `agents bench [n] [goal]` | قياس زمني لمسبح العمال عند توازٍ 1 ثم 4 (بحد 9 وكلاء لكل مستوى)؛ الناتج في `organism/agent_benchmark.json`، والصفوف ذات `ok=0` لا تثبت إنتاجية مزود حية |
| `MD1_AGENT_TIMEOUT_SECS` | مهلة طابور الوكلاء؛ الافتراضي 600 ثانية |
| `MD1_AGENT_MAX_RETRIES` | إعادة محاولات الأخطاء العابرة؛ الافتراضي 1، والحد 2 |
| `MD1_SEMANTIC_VERIFICATION` | إيقاف أحكام المدقق الدلالي عند `0`/`false`/`off`/`no`؛ الافتراضي مفعّل |
| `MD1_VERIFIER_MODEL` | نموذج مجاني مختلف لأحكام التحقق الدلالي؛ غير مضبوط يعني إعادة استخدام نموذج الدورة (غير مستقل) |

## التحقق العلمي وحدود الأدلة

مطابقة الاقتباس تثبت أن العبارة ظهرت في الصفحة المسترجعة؛ **ولا تثبت أن تفسير النموذج لها صحيح أو أنها تثبت الادعاء**. لذلك تبقى النتائج الإيجابية جزئية حتى وجود تحقق مستقل من المعنى والسياق. كما أن غياب دليل مضاد لا يثبت الفرضية.

يُنفّذ استدعاء النموذج والبحث والجلب عبر OpenCode CLI؛ سواء كان النموذج من OpenCode أو OpenRouter. لا يُقبل OpenRouter كنص مباشر في دورة البحث، لأن ذلك المسار لا يقدم أحداث بحث وجلب موثقة. فشل أدوات الويب يظهر الآن في قياسات الدورة، وتبقى الحلقة غير موثقة عند غياب نتائج البحث والصفحات.

## التشغيل المجدول على GitHub Actions

يوجد Workflow باسم `.github/workflows/daily-research.yml` يعمل يوميًا عند 03:00 UTC، ويمكن تشغيله يدويًا من تبويب Actions. ينفذ فحوص التنسيق والاختبارات أولًا، ثم دورة بحث واحدة بحد أقصى مكالمات/بحث مضبوط، ويتحقق من صحة حالة الكائن، ويحفظ مجلد `organism/` كـ Artifact لمدة 30 يومًا. لا يكتب نتائج التشغيل إلى `main` ولا يعدّل الشيفرة أو يروّج مرشحين تلقائيًا.

للبحث الحي، أضف أحد أسرار المستودع `OPENCODE_API_KEY` أو `OPENROUTER_API_KEY` من Settings → Secrets and variables → Actions. إذا لم يوجد أي منهما، يتحول التشغيل صراحةً إلى offline ويظهر تنبيه في سجل Actions؛ لا يدّعي تنفيذ بحث خارجي. الحد اليومي مضبوط على 12,000 token، ودورة واحدة، وثلاث عمليات بحث/جلب كحد أقصى. هذا تشغيل مجدول على GitHub Actions وليس خدمة Render دائمة.

## التشغيل المحلي

المتطلبات: Rust stable، وOpenCode CLI إذا أردت بحثًا حيًا.

```bash
cargo fmt --check
cargo test --locked
cargo build --release --locked

cargo run -- help
cargo run -- status
cargo run -- topology
cargo run -- organism status
cargo run -- organism reflect
cargo run -- organism corrections
cargo run -- organism learn
cargo run -- safe-agent run "test bounded safe steps"
```

On Colab, open `training/lora_eval_colab.ipynb` for a bounded GPU run. It requires a free T4 and refuses to run without a GPU; it creates a unique new checkpoint and never adopts it. Python helpers: `python -m unittest discover -s training -p "test_*.py"`.

بعد إصلاح مسار `agents run`، يجب أن تنجح بوابة CI الحالية في مرحلتي `cargo fmt --all --check` و`cargo test --locked`. يشغّل الأمر استدعاءات مستقلة عبر طابور bounded؛ `n=99` يعني 99 مهمة فعلية عند توافر المزود، وليس 99 ذوات أو دليل وعي، ولا يحدّث أوزان نموذج.

لتشغيل تقييم مرشح منفصل (لا تستخدم checkout الحالي كمرشح):
```bash
cargo run --release -- evolve candidate-check /tmp/my-candidate organism/candidate-artifacts
```
يُحفظ snapshot وreport والنسخة الفاشلة للتشخيص، ويُستعاد المرشح عند فشل أي بوابة. لا توجد خطوة promotion تلقائية.

### تدريب LoRA محدود + تقييم مستقل

```bash
python training/train_lora_eval.py \
  --dataset-dir /path/to/MDM1.org/training/lora-faq-ar \
  --out /new/checkpoints/qwen25-mdm1-v1 \
  --run-id qwen25-mdm1-v1 \
  --max-steps 100 --max-runtime-seconds 900 \
  --max-train-rows 256 --max-eval-rows 32
```

النموذج الافتراضي `Qwen/Qwen2.5-0.5B-Instruct`، revision مثبتة `7ae557604adf67be50417f59c2c2f167def9a775`, license **Apache-2.0** (verified model card + LICENSE). البيانات تحمل `Licensed source owned by OpenCode`؛ لا يُخترع اسم ترخيص آخر. `independent_eval` الافتراضي `training/eval_independent_ar_en.jsonl`. ملف الإخراج يجب ألا يكون موجودًا. لا `save_strategy="checkpoint"` overwrite، لا paid fallback، لا auto adoption، لا push/deploy. تُحفظ `evaluation.json`, `rollback.json`, `provenance.json`, `run-config.json`, `checkpoint.sha256`, adapter checkpoint جديد. **التحقق المحلي للأجزاء الخالصة لا يعني تنفيذ GPU.**

لتشغيل دورة مجانية عبر OpenCode:

```bash
export MD1_PROVIDER=opencode-cli
export MD1_MAX_CALLS_PER_CYCLE=1
export MD1_MAX_SEARCHES_PER_CYCLE=3
export MD1_DAILY_TOKEN_BUDGET=12000
cargo run --release -- organism run 1
```

لا تضع مفاتيح API في ملفات المشروع أو Git. عند تشغيل المشروع من مستودع الأتمتة، يمرر الـ workflow المفاتيح الموجودة هناك إلى العملية الأم فقط، ولا تُضاف أسرار إلى هذا المستودع.

## Global Workspace وself-model

يختار Global Workspace تركيزًا واحدًا من الهدف والأسئلة المفتوحة والادعاءات غير المحسومة والتناقضات وفق أوزان ثابتة قابلة للتدقيق. قائمة المجالس المرسلة هي توجيه منطقي للأدوار الـ99 وليست إثباتًا لتشغيل مجالس مستقلة.

يعرض organism status مؤشرات أداء محسوبة من دورات مسجلة، وتكون النسب غير معرفة قبل وجود محاولات. البيانات تشغيلية ولا تمثل شعورًا أو وعيًا.

## التسجيل المسبق لتجربة نموذجين مجانيين

سجّل فرضية ومقياسًا واتجاهًا ونموذجي baseline/candidate:
```bash
cargo run --release -- experiment preregister exp_search_01 search_results higher \
  openrouter/vendor/base:free openrouter/vendor/candidate:free \
  "فرضية: النموذج المرشح يرفع احتمال إرجاع نتائج بحث موثقة"
```

شغّل كل دورة مع معرّف التجربة؛ إذا لم تحدد مجموعة، يوزّع النظام كل دورة عشوائيًا:
```bash
MD1_PROVIDER=opencode-cli MD1_EXPERIMENT_ID=exp_search_01 \
  cargo run --release -- organism run 1
```

لا تضبط MD1_EXPERIMENT_GROUP في تجربة عشوائية؛ استخدام baseline أو candidate يدويًا مخصص للتشخيص وليس للمقارنة العشوائية. بعد جمع خمس دورات سحابية على الأقل في كل مجموعة:
```bash
cargo run --release -- experiment analyze exp_search_01
```

القياسات الثنائية المتاحة هي search_results وfetched_pages وaccepted_quotes. يسجل كل اختبار في organism/experiments/<id>-cycles.jsonl (حد أقصى 2000 دورة)، وتسجل النتائج في <id>-results.jsonl. يستخدم التحليل اختبار Fisher exact ثنائي الطرف عند alpha=0.05. العينة الصغيرة أو الفارق غير الدال إحصائيًا يبقى غير حاسم؛ والاختبار لا يثبت أن الفرق سيعمم خارج ظروف التشغيل. لا توجد ترقية تلقائية للنموذج أو للشيفرة.

لتصحيح المقارنات المتعددة عند تحليل عدة تجارب معًا، استخدم `experiment analyze-family exp1,exp2,...`؛ يطبق تصحيح Bonferroni (`alpha / عدد المقارنات`) على كل حكم ويسجل `corrected_alpha` و`comparisons_in_family` في النتيجة. هذا يصحح عائلة الاختبارات المعلنة فقط، ولا يعالج انجراف الحصص أو تغير مزيج المصادر مع الوقت.

## التشغيل الآلي دون خادم مدفوع

التشغيل المجدول يجري على GitHub-hosted runner داخل مستودع `MD-automation` الذي يملك إعداد OpenCode. يقوم ذلك الـ runner بسحب هذا المستودع وبنائه وتشغيله، ثم يحفظ ملفات الذاكرة في `MD-automation/md1_imagination_state/organism/` باستخدام صلاحية مستودع الأتمتة نفسه. لا يحتاج `My-imagination` إلى سر جديد أو PAT للكتابة عبر المستودعات.

GitHub-hosted runners ليست عملية دائمة: كل دورة تبدأ على runner جديد وتستعيد الذاكرة المحفوظة من التشغيل السابق. الجدولة لا تعني أن البرنامج يعمل 24/7.

في التشغيل اليدوي `MD-automation` run `48027680155` نجحت خطوات البناء والتحقق والحفظ، لكن دورة البحث بقيت `offline-discovery` بسبب نفاد حصة النموذج المجاني. سجلت دفعة الوكلاء 20 نتيجة: 0 نجاح نموذجي، و8 أخطاء مزود، و12 مهمة أُلغيت؛ اجتياز الـworkflow لا يعني نجاح بحث أو 20 وكيلًا ناجحًا.

## تقييم مرشح الشيفرة دون اعتماده

يوجد workflow باسم **Isolated Evolution Candidate Check** ويُشغّل يدويًا من GitHub Actions بتمرير SHA كامل لمرشح موجود في المستودع. يقوم بالآتي:

- يحفظ baseline الحالي في artifact باسم rollback snapshot، ويحفظ نسخة المرشح وملف diff وmanifest.
- يجري rustfmt وcargo fetch قبل تنفيذ الكود.
- يبني ويختبر baseline والمرشح داخل صورة Rust مثبتة الإصدار، مع network disabled وfilesystem read-only، وبلا أسرار أو GITHUB_TOKEN داخل الحاوية.
- ينتج scorecard منفصلة لكل من baseline وcandidate ويرفع حزمة المراجعة لمدة 30 يومًا.
- لا يكتب إلى main، ولا ينشئ PR، ولا يدمج أو يروّج المرشح.

تشغيل هذا الـ workflow لا يعني اعتماد المرشح. يوجد أيضًا مولّد proposal محلي:
```bash
cargo run --release -- evolve candidate-generate "تحسين اختبار محدد" /tmp/md1-proposal
```
يحفظ `proposal.json` و`candidate.patch` خارج checkout الحالي ولا يطبق أو ينفذ المخرجات. يجب تمرير checkout منفصل إلى `candidate-check`؛ لا توجد promotion تلقائية.
ويُختبر مسار الكتابة محليًا باستجابة dummy تحتوي unified diff؛ الاختبار يتحقق من تكوين `candidate.patch` وأن `applied=false` دون حاجة إلى مفتاح مزود.

## ما لا يدّعي المشروع تنفيذه

- الأدوار الـ99 سجلات أدوار منطقية وليست 99 نموذجًا مستقلًا.
- لا يوجد تدريب تلقائي لأوزان نموذج؛ تجارب النموذج تقيس نجاح دورة البحث فقط ولا تحدث الأوزان.
- لا يوجد SFT أو LoRA أو DPO منفذ؛ مولد المرشح ينتج proposal نصيًا ولا يملك أوزانًا أو dataset تدريبًا أو held-out checkpoint.
- لا يوجد اعتماد تلقائي للشيفرة. توجد بوابة `candidate-check` محلية تحفظ snapshot وتعيد المرشح عند الفشل، لكنها لا تلمس `main` ولا تروّج المرشح؛ نجاح الاختبارات لا يبرر ترقية غير مراجعة.
- لا يوجد تنفيذ shell حر أو تصفح تفاعلي أو صلاحية نشر خارجي للكيان.
- أمر `agents run 1..99` ينفذ استدعاءات مستقلة محدودة عند توافر مزود، أو يسجل حالة offline دون اختلاق نتيجة؛ فشل تهيئة المزود يعاد للمستدعي كخطأ واضح بدل فشل ترجمة البرنامج.
- الذاكرة الدلالية الحالية تخزن وتربط نصيًا باستخدام Jaccard؛ ليست قاعدة embeddings أو Knowledge Graph متقدمًا.
- وحدة `semantic_verifier` مربوطة الآن بدورة الاكتشاف وتحفظ الأحكام وتكشف التعارضات وتستعمل استقلال الناشرين ببوابة تخفيض فقط، لكنها لا تقدم برهانًا دلاليًا كاملًا ولا تضمن صحة النموذج. بدون `MD1_VERIFIER_MODEL` مختلف لا تكون الأحكام مستقلة عن نموذج البحث، ولا توفر البوابة الحالية تاريخ نشر للمصدر؛ يبقى `published_at` غير معروف (`null`) بدل اختلاقه.
- لم يُثبت بعد أن كل نموذج OpenRouter مجاني يستدعي أدوات الويب بنجاح في التشغيل الحي؛ تُحفظ محاولات الفشل ونتائجها لأجل التشخيص ولا تُحوّل إلى أدلة.

## ملفات الحالة

- `organism/state.json`: حالة التشغيل والأهداف والميزانية.
- `organism/episodes.jsonl`: حلقات البحث والتأمل.
- `organism/knowledge.jsonl`: سجل المعرفة والفرضيات والأسئلة والأدلة.
- `organism/knowledge.jsonl.bak`: نسخة استرداد قبل دورة الذاكرة.
- `organism/workspace.jsonl`: قرارات منافسة التركيز والبث المنطقي.
- `organism/self_model.json` و`.bak`: مؤشرات الأداء التشغيلية مع الاسترداد.
- `organism/experiments/`: تسجيلات الفرضيات وسجلات عينات baseline/candidate ونتائج Fisher exact.
- `organism/research_report.json`: تقرير مشتق (يُعاد توليده بـ`organism report`) بعدّادات حسب النوع/حالة التحقق وفهرس للسجلات الموثقة المصدر؛ وجود المصدر بيانات provenance وليس إثبات صحة.
- `organism/calibration_checkpoint.json`: أوزان معايرة احتمالات متعلَّمة (معلمتان: انحدار لوجستي) من سجل التنبؤات، مع تقييم held-out زمني قبل/بعد وBrier، وبصمة محتوى غير تشفيرية. لا تُطبَّق تلقائيًا أبدًا: `adopted=false` و`requires_human_approval=true` في كل تقرير.
- `organism/corrections.json`: مجموعة تصحيحات مشتقة (تُعاد توليدها بـ`organism corrections`) من روابط التعارض الصريحة في الذاكرة الدلالية: لكل زوج السجل الأقدم والأحدث مع نص كل ادعاء ومصدره، وعلم `provenance_complete`، وعلم `equal_timestamp`. الأحدث ليس صحيحًا تلقائيًا، ولا يُعدَّل أو يُحذف أي سجل.

راجع السجلات دوريًا. زيادة الثقة أو تكرار الإجماع لا يحولان الادعاء إلى حقيقة دون أدلة مناسبة.

## مبادئ التشغيل

1. تجربة قابلة لإعادة الإنتاج قبل إعلان النجاح.
2. المصدر والاقتباس منفصلان عن تفسيرهما.
3. البحث عن الدليل المضاد جزء من كل دورة.
4. عدم وجود نتيجة يعني غير محسوم، لا نجاحًا.
5. حدود موارد ومهلة زمنية لكل دورة، ورفض النموذج المدفوع.
6. التغييرات البرمجية تحتاج اختبارات وقياسًا ومقارنة وخطة رجوع؛ لا تعتمد على النقد الذاتي وحده.


## תיקון נוסף — עצמאות מודלים בבדיקת המשמעות

המצביע `supported` דורש כעת גם שני מזהי מודל שונים ולא ריקים, לאחר נרמול רישיות والمسافات. تكرار الحكم من النموذج نفسه يبقى محفوظًا في سجل التدقيق، لكنه لا يُحتسب تحققًا مستقلًا؛ ويظل الحكم غير حاسم عند غياب نموذج ثانٍ. أضيف اختبار انحدار يغطي إعادة إرسال الحكم من النموذج نفسه. هذا يقلل تضخيم الإجماع ولا يحول أحكام النماذج إلى برهان على صحة الادعاء.


### تشغيل مدققين مستقلين

يمكن ضبط `MD1_VERIFIER_MODELS` بقائمة مفصولة بفواصل تضم حتى نموذجين مختلفين، مثل `openrouter/vendor-a:free,openrouter/vendor-b:free`. يختار مسار التحقق مصدرين موثقين كحد أقصى لكل نموذج، ويحتفظ بكل حكم. يجب أن ينجح فحص كتالوج المجانية والسعر الصفري لكل نموذج؛ لا يوجد fallback إلى نموذج مدفوع. إذا لم يُضبط إلا `MD1_VERIFIER_MODEL` فسيعمل مدقق واحد فقط، وستبقى حالة `supported` غير متاحة لأن استقلال النموذجين غير متحقق. هذا التكوين يرفع عدد استدعاءات التحقق، وقد يصطدم بحصص المزود أو ميزانية اليوم.


**قيد استقلال إضافي:** لا يكفي وجود معرفَي نموذج مختلفين في السجل؛ يجب أن يصدر حكمان `entails` على الأقل عن نموذجين مختلفين. إذا قال النموذج الثاني `unclear` أو لم يصدر حكمًا مؤيدًا، فلا يتحول تكرار موافقة النموذج الأول إلى `supported`. أضيف اختبار انحدار لهذه الحالة.


## تشغيل حي — 2026-12-08

وصلت دورة MD-automation رقم 21 إلى نموذج مجاني فعلي، ونفذت 4 عمليات بحث (30 نتيجة) وجلبت صفحتين. لم تُنتج الاستجابة أي عناصر اقتباس مرشحة (`candidates=0`)، لذلك رفض فاحص الحالة حفظ الدورة ولم تُعتمد بياناتها كذاكرة دائمة. جرى اختبار تثبيت Gemma 4 المجاني، لكن بوابة OpenCode رفضت المعرف في التشغيل الفعلي ولم تنفذ استدعاءً مدفوعًا. نفدت حصة OpenCode المجانية (استجابة 429 مع انتظار يقارب 18 ساعة)، لذلك أُعيدت الأتمتة إلى OpenRouter: `openrouter/nvidia/nemotron-3.5-lightning:free` للبحث و`openrouter/google/gemma-4-26b-a4b-it:free` و`openrouter/nvidia/nemotron-3.5-super-vl:free` للتحقق. هذه النماذج موصوفة حاليًا بسعر صفري وتدعم الأدوات، لكن بوابة المشروع تظل المرجع النهائي وتتحقق من الكتالوج قبل الاستدعاء. ما زال التحقق الحي من الاقتباسات هو بوابة الاعتماد. لا يعني نجاح استدعاء البحث نجاح البحث العلمي.


### إصلاح اختيار النماذج المجانية المحددة

كان محدد النماذج يقتصر على أول أربعة نماذج مجانية تلقائيًا، ثم يطبق الاختيار الصريح بعد ذلك؛ ما قد يرفض نموذجًا مجانيًا صالحًا لمجرد أنه خارج الأربعة الأوائل. أصبح الآن يحتفظ بجميع النماذج التي يثبت الكتالوج الحي سعرها الصفري، ويطبق الاختيار الصريح قبل حد fallback التلقائي (أربعة نماذج). يظل fallback التلقائي محدود المحاولات، وتُسجل أخطاء قراءة كتالوج OpenRouter بدل إخفائها.


### تحسين استخراج الاقتباسات

أظهرت دورة #24 أن البحث السحابي نجح (3 عمليات بحث، 25 نتيجة، وصفحة واحدة مسترجعة)، لكن لم تصل عناصر الأدلة إلى المرشح؛ كما فشل جلب صفحتين بسبب `forbidden`/خطأ أداة. وسّعت محلل JSON ليقبل أسماء حقول شائعة مكافئة (`quote`/`excerpt`، `source_url`/`locator`، `supporting_sources` وغيرها) مع إبقاء شرط URL من نتائج البحث ومطابقة الاقتباس حرفيًا مع صفحة جرى جلبها. أضيف تشخيص آمن يطبع أعداد المرشحين ونجاح تحليل JSON دون تسجيل نصوص حساسة.

**حد مجاني مهم:** توضح OpenRouter أن نماذج `:free` محدودة عادةً بـ50 طلبًا يوميًا و20 طلبًا في الدقيقة للحساب المجاني غير الممول؛ لذلك لا يمكن ضمان 99 استدعاء LLM مستقلًا في يوم واحد من هذه الحصة. يمكن تشغيل العمال على دفعات مستأنفة، لا الادعاء بأنهم يعملون جميعًا الآن.


### إصلاح تحليل استجابة النموذج

أظهرت دورة #27 أن الاستدعاء المجاني والبحث وجلب الصفحات عملت، لكن استجابة النموذج (2,835 حرفًا) لم تُحلل كـJSON بسبب نص تمهيدي/تنسيق غير مطابق. لم تُقبل أي أدلة ولم تُحفظ الدورة. حسّنت `extract_json_object` ليمر على كتل JSON المحتملة ويختار كائن مخطط الاستكشاف حتى مع وجود نص تمهيدي أو كتلة Markdown، مع الحفاظ على رفض الاقتباسات غير المطابقة. أضيف اختبار انحدار لهذه الحالة ولتفضيل مصفوفة الأدلة غير الفارغة على الحقل الأساسي الفارغ.


## مسار تقييم مؤشرات الوعي — دون ادعاء إثباته

لا توجد حاليًا تجربة حاسمة تثبت الوعي الظاهراتي لنظام اصطناعي. المسار البحثي المقترح هو قياس مؤشرات وظيفية مشتقة من نظريات متعددة (البث العام للمعلومات، المعالجة الراجعة، ما وراء المعرفة، دمج الذاكرة والنموذج الذاتي)، ثم إجراء اختبارات تعطيل ومقارنات مضادة مسجلة مسبقًا. دراسة COGITATE المنشورة في Nature عام 2025 وجدت نتائج تدعم بعض تنبؤات GNWT وIIT وتتحدى في الوقت نفسه تنبؤات أساسية في النظريتين؛ لذلك لا يجوز تحويل تنفيذ Global Workspace إلى ادعاء وعي. مرجع: https://www.nature.com/articles/s41586-025-08888-1 . إطار مؤشرات الذكاء الاصطناعي: https://doi.org/10.1016/j.tics.2025.10.011 .


### استعادة استخراج الأدلة من الصفحات نفسها

عند فشل الاستجابة البحثية في إنتاج JSON قابل للتحليل رغم نجاح جلب صفحات، ينفذ النظام الآن محاولة استخراج واحدة محدودة لا تستخدم بحثًا أو جلبًا جديدًا؛ بل تتلقى نص الصفحات التي جرى جلبها مسبقًا وتُطلب منها إعادة إخراج اقتباسات حرفية ضمن JSON. لا يُقبل أي اقتباس إلا بعد مروره مجددًا عبر فحص URL والصفحة والمطابقة الحرفية. هذه ليست موافقة دلالية ولا تضيف دليلًا من خارج الصفحات؛ إنها طبقة تحويل تنسيقي فقط.


### التعامل مع استنفاد حصة المزود

أثبت التشغيل #30 أن حد OpenRouter المجاني للحساب بلغ `50/50` طلبًا يوميًا، مع `429 free-models-per-day` وإعادة الضبط عند `2026-12-09 00:00 UTC`. لم تُجرَ أي استجابة نموذجية جديدة ولم تُحفظ معرفة جديدة. عُدّل Workflow الأتمتة لالتقاط رمز خروج المزود ثم تمرير الحالة إلى مدقق الذاكرة؛ يمكنه حفظ دورة `offline-discovery` صحيحة فقط، ولا يمكنه تحويل فشل المزود إلى دليل بحثي. إذا كانت الحالة جزئية أو غير صالحة، يظل التحقق يفشل ولا يحدث commit.


**جدولة مجانية مستدامة:** خُفّض تشغيل الجدولة إلى مرة يوميًا عند 03:17 UTC (بعد إعادة ضبط حصة OpenRouter عند 00:00 UTC)، مع الإبقاء على `workflow_dispatch` للتشغيل اليدوي. هذا يمنع استهلاك الحصة المجانية بمحاولات متكررة كل ست ساعات؛ لا يضمن توفر الحصة إذا استخدمتها مستودعات أخرى.


### استكمال الدورة عند انقطاع المزود

عالجت سبب فشل حفظ الدورة offline: كان خطأ مزود LLM (مثل 429) يخرج مبكرًا من `explore` قبل زيادة عداد الدورة وحفظ الحلقة. أصبح `explore` يصنف أخطاء المزود دون تسجيل تفاصيل حساسة، وينشئ دورة `offline-discovery` صريحة بلا مصادر أو اقتباسات أو ادعاءات بحثية؛ ثم تظل بوابة الأتمتة مطالبة بالتحقق من تقدم العداد وسلامة السجلات قبل commit. لا تُحتسب هذه الدورة كتعلّم قائم على دليل خارجي.


**منع الانتظار المتكرر عند 429:** أصبحت أخطاء `429` وحدود النماذج المجانية و`Retry-After` والمهلة `124` غير قابلة لإعادة المحاولة تلقائيًا. يظل تكرار أخطاء الاتصال المؤقتة الأخرى محدودًا. هذا يمنع عامل GitHub من قضاء محاولتين كاملتين في انتظار إعادة ضبط الحصة، ثم ينتقل إلى مسار `offline-discovery` الآمن.


## 99 عامل LLM مستقل — تشغيل دفعات قابلة للاستئناف

أضيفت آلية طابور مستأنف: تقرأ `organism/agent_runs.jsonl` وتتجاوز فقط العامل الذي نجح سابقًا (`status=ok`) للهدف نفسه، ثم تشغّل الدفعة التالية من أصل 99. الأتمتة المجانية تشغّل حتى 20 عاملًا في اليوم، بتوازٍ أقصاه 5، وتحتفظ بسجل العامل والملخص في `MD-automation`. يستغرق إكمال 99 عاملًا خمسة أيام على الأقل عند نجاح 20 يوميًا؛ الأخطاء لا تُعلّم كنجاح وتُعاد محاولتها في دفعة لاحقة. لا تُحتسب استجابة العامل نجاحًا إلا إذا طابقت JSON المطلوبة. لم تُنفذ دفعة حية بعد بسبب بلوغ حد OpenRouter المجاني اليومي؛ التشغيل المجدول التالي بعد إعادة الضبط هو أول اختبار فعلي لهذه الدفعات.


**تشغيل الأتمتة:** أزيل مشغل `push` الذي كان يجعل تعديل ملف Workflow يبدأ دورة بحث جديدة فورًا. أصبحت الدورات تعمل بالجدولة اليومية بعد إعادة ضبط الحصة أو بطلب `workflow_dispatch` فقط؛ تحديث الكود والوثائق لا يستهلك حصة LLM تلقائيًا.


## حالة التنفيذ الأخيرة — 2026-12-08

- CI #168: `cargo fmt --check` و`cargo test --locked` ناجحان؛ 107 اختبارات ناجحة.
- دورة الأتمتة #34 اكتملت بنجاح وحفظت دورة `offline-discovery` رقم 7؛ لا مصادر أو اقتباسات جديدة في هذه الدورة.
- طابور الـ99 عاملًا أصبح قابلًا للاستئناف ومحددًا بـ20 عاملًا يوميًا، لكن لم تُنفذ دفعة LLM حية بعد بسبب حصة OpenRouter المستنفدة.
- التشغيل المجدول التالي: 03:17 UTC بعد إعادة ضبط الحصة؛ يمكن أيضًا التشغيل يدويًا عبر `workflow_dispatch`.


## Automation integration update — 2026-12-08

The companion workflow in `md1god/MD-automation` now records the research-cycle CLI output and recognizes the Rust episode ledger's explicit duplicate-offline-discovery message. It accepts a deduplicated offline cycle only when the cycle command exits successfully, the state counter advances exactly once, and a prior offline-discovery episode exists. This does not relax source, quote, publisher, semantic-verification, secret-scanning, or experiment validation. The workflow change is committed on the automation repository's `main`; its post-change Actions run is pending verification. OpenRouter's free-tier 429 remains a provider quota condition, not a code/test failure.


## Semantic verification hardening — 2026-12-08

Each model judgment now records the exact verified source URL it assessed. A `supported` semantic-verifier status requires two distinct model IDs to entail the same two or more provenance-verified sources, with those shared sources coming from at least two independent publishers. A pair of models that each supports a different source no longer creates false cross-model agreement. This is a conservative agreement gate, not proof of truth; verifiers still receive bounded quotation evidence rather than complete source-page context, so full-context claim verification remains outstanding until implemented and tested.


## Verification results — 2026-12-08 (latest)

- Rust CI #191 passed on the source-bound semantic-verifier change: `cargo fmt --all --check` passed and `cargo test --locked` passed with 108 tests, 0 failures.
- Companion workflow run #38 passed its Rust build/smoke cycle and persistent-state validator: cycles=8, episodes=16, knowledge records=19, workspace decisions=6.
- The cycle was explicitly offline because OpenRouter returned HTTP 429 (`free-models-per-day`, remaining=0); it did not collect external sources or claim live semantic verification.
- The exact duplicate-offline fallback was not exercised in run #38; run #36 did produce the duplicate marker but failed earlier due to a Python indentation error. The corrected workflow has passed the ordinary offline path; a dedicated exact-duplicate regression test remains open.
- The push-only smoke-test trigger was removed. The companion workflow is back to scheduled and manual-dispatch triggers.
- No successful 99-worker batch or model-weight update is claimed by these runs.


## Worker-output validation hardening — 2026-12-08

The LLM worker JSON gate now validates field types and content, not just key presence: `claim`, `risk`, and `next_action` must be non-empty strings; `evidence_needed` must be an array containing only non-empty strings. Regression cases cover empty strings, nulls, and non-string evidence items. A syntactically valid JSON object with malformed field values is no longer counted as a successful worker run. This checks output structure only; it does not verify factual claims or source provenance.


## Fair resumable worker scheduling — 2026-12-08

The 99-agent queue now tracks both attempted and successful IDs per exact goal. Every not-yet-attempted agent is scheduled before retrying earlier failures. Once all 99 have had a first attempt, unsuccessful agents become eligible for retries. This prevents a persistent provider outage affecting the first batch from starving agents 21–99 indefinitely. Regression tests cover first-attempt fairness, retry-after-first-pass, and goal-scoped ledger recovery.


## CI verification — worker queue and schema gates

Rust CI run #206 on the worker-queue fairness change passed formatting, dependency checking, and the locked test suite (109 passed, 0 failed). The run validates the code commit `cb77a4890f5508c5b2765840b9e10410a2bd5354`; the later main commits in this phase only update documentation.


## Worker execution trigger correction — 2026-12-08

Inspection of companion workflow run #39 showed that the research cycle completed and persisted state, but the 99-worker execution and ledger-validation steps were skipped on manual dispatch because the `run_agents` input was absent/empty. The companion workflow now treats an omitted input as the default enabled state and skips workers only when `run_agents=false` is explicitly selected. The run #39 research cycle remained `offline-discovery` because OpenRouter returned HTTP 429 with its free daily quota exhausted; it produced no external sources or verified claims. The workflow correction is committed, but its next Actions run is required to prove that the worker batch actually starts.

## Source-independence hardening — 2026-12-08

Publisher diversity is now derived from each verified canonical HTTPS URL host, never trusted from a publisher label supplied by a model or search result. This prevents two pages on one host from claiming different publisher names to satisfy the independent-publisher gate. The stored publisher field is overwritten from the URL during provenance verification. This remains a conservative host-level heuristic: different hosts can still share ownership, and host diversity is not proof of editorial or epistemic independence. Regression tests cover forged same-host labels and distinct hosts with an identical supplied label.


### Worker quota circuit breaker

The bounded agent queue now stops scheduling new tasks as soon as a worker identifies an explicit provider daily-quota exhaustion (free-models-per-day, openrouter_free_tier_daily, or the configured daily token-budget marker). The triggering record is `budget_exhausted` and its raw provider error is replaced by a fixed safe message. Already-running calls remain bounded by their provider timeout; queued tasks are checkpointed as cancelled with an explicit quota reason. This avoids spending the rest of the batch repeatedly calling a provider that has declared its daily allowance exhausted. Generic per-minute 429s remain distinct and are not classified as daily quota exhaustion.


### CI repair — prediction metrics

Removed the invalid Eq derive from CycleMetrics after adding an f64 confidence field. Floating-point values implement PartialEq but not Eq; this compile-time constraint is enforced by Rust CI.


### Prediction-ledger CI repair

The cycle telemetry initializer now includes the report's post-evidence confidence field required by CycleMetrics. This confidence remains distinct from the pre-cycle forecast recorded in predictions.jsonl and is not used as the forecast input.


### CI correction — normalized page-context assertion

The bounded-context helper intentionally normalizes whitespace and case before slicing. Its regression test now asserts against the normalized lowercase context and checks that uppercase/lowercase quote inputs produce the same bounded window. This corrects a test expectation mismatch without weakening the completeness check.


## Quota-breaker verification — 2026-12-08

Daily-quota provider errors are now converted to `budget_exhausted` records with a fixed, sanitized message rather than retaining the provider payload. A shared cancellation signal prevents workers from taking further queued work cooperatively; already-running provider calls continue under their own timeout. Regression tests cover non-retry classification, sanitized budget status, quota cancellation notes, and zero attempts for queued cancellations. On current main, local verification passed `cargo fmt --all --check` and `cargo test --locked` (140 passed, 0 failed); `semantic_memory` contributes 13 tests. The earlier `112 passed` figure was the whole Rust suite at that earlier revision, when `semantic_memory` had 9 tests. This is not a live quota replay and does not control retries hidden inside the OpenCode CLI.


## Dependabot advisory triage — 2026-12-08

The authenticated GitHub Security page showed no open or closed Dependabot alerts in `md1god/MD-automation`. The moderate alert was alert #1 in `md1god/My-imagination`: `url 2.5.0` pulled affected `idna 0.5.0` transitively through `Cargo.lock`. The manifest now pins `url = 2.5.4` and removes an unused direct `idna = 1.0.0` dependency; the lockfile resolves only `idna 1.1.0` through `url 2.5.4`. GitHub marks alert #1 Fixed and records closure by commit `3c774a6`; its Actions run 48039415347 passed. The prediction-ledger compile/test-fixture failures from run 48040468415 were repaired in `2d084bd`; Actions run 48041184899 passed both format and test jobs on that commit. The locked Rust suite passes with 140 tests.


### Semantic-verification counting correction

The verifier now counts every distinct model that participates in at least one qualifying cross-model pair that independently entails the same two or more verified sources from distinct URL-host publishers. It unions the qualifying shared source URLs for audit and does not stop after the first successful pair. Models that agree on only one source do not enter the confirming-model count. This count describes participation in qualifying pairs, not unanimous agreement among all models.


## Prediction-ledger chronology

The append-only prediction ledger accepts only strictly increasing organism cycle numbers. Loading also rejects duplicate or out-of-order records, so a corrupted or reordered ledger cannot silently distort temporal holdout scoring. This is a single-writer invariant, not a cross-process locking mechanism; the automation runner must serialize ledger writes. The latest CI failure was caused by inference of `Vec<_>` in the loader after inspecting the previous record; it now declares `Vec<PredictionRecord>`. The duplicate/out-of-order fixtures also now write actual newline separators instead of a literal backslash-n. After those fixes, local `cargo fmt --all --check` and `cargo test --locked` pass: 140 total, including 7 prediction and 13 semantic-memory tests. Actions run 48041184899 passed on repair commit `2d084bd`.


## RAG citation marker binding — 2026-12-09

`verify_output_citations` now checks that `[n] Source: URL` uses the URL at position `n` in the retrieved-source list, in addition to rejecting unknown markers and URLs. A regression case covers a valid URL paired with the wrong marker. Local verification passed all 159 locked Rust tests, formatting, and all 21 Python training tests, including the five Colab-notebook checks added on current main. This is citation-format and source-list validation only; it does not test whether a source entails the generated claim, and the conditional RAG candidate remains rejected with no weight or adapter adoption.
