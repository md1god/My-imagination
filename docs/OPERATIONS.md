# دليل التشغيل

## المتطلبات
- Rust stable وCargo.
- اتصال إنترنت ومفتاح Anthropic فقط لأمر \`seed\` الذي يستخدم محرك البحث القديم.
- أوامر \`status\` و\`topology\` و\`plan\` و\`demo\` تعمل محليًا دون مفتاح.

## أوامر
\`\`\`bash
cargo test --locked
cargo run -- status
cargo run -- topology
cargo run -- plan "ابحث عن علاقة قابلة للاختبار بين الظاهرتين"
cargo run -- demo
\`\`\`

PowerShell:
\`\`\`powershell
$env:ANTHROPIC_API_KEY="YOUR_KEY"
$env:CLAUDE_MODEL="claude-haiku-4-5-20251001"
cargo run -- seed 1
\`\`\`

## البيانات
- \`identity.json\`: هوية ومبادئ التشغيل.
- \`memory.json\`: ذاكرة Genesis Seed القديمة.
- \`research/records.jsonl\`: سجل فرضيات وتجارب.
- \`research/tasks.jsonl\`: سجل خطط المهام.

## حدود التشغيل
الجدولة الحالية توزع أدوارًا منطقية على 99 سجل وكيل. لا تشغل 99 نموذجًا لغويًا مستقلًا. بحث الويب الفعلي متاح عبر موصل Anthropic الموجود فقط في مسار Genesis Seed؛ خطة المهام المحلية لا تدّعي أنها بحثت الإنترنت. لا يوجد تدريب تلقائي للأوزان ولا صوت أو رؤية مفعّلان في هذا الإصدار.
