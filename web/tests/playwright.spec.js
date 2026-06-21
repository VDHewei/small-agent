/**
 * Small Agent — Web UI Playwright 自动化交互测试
 * ============================================================
 *
 * 前置条件:
 * 1. 启动后端: cargo run -- serve (默认 http://localhost:8080)
 * 2. 安装 Playwright: npx playwright install chromium
 *
 * 运行方式:
 *   npx playwright test web/tests/playwright.spec.js
 *
 * 或直接运行:
 *   node web/tests/playwright.spec.js
 */

const { chromium } = require('playwright');

const BASE_URL = process.env.BASE_URL || 'http://localhost:8080';
const TIMEOUT = 10000;

let browser, page;

// =============================================================
// 测试辅助函数
// =============================================================

async function setup() {
  browser = await chromium.launch({ headless: true });
  const context = await browser.newContext({
    viewport: { width: 1280, height: 800 },
    locale: 'zh-CN',
  });
  page = await context.newPage();
}

async function teardown() {
  if (browser) await browser.close();
}

/** 等待 Agent 回复完成 */
async function waitForResponse() {
  // 等待打字指示器出现并消失
  await page.waitForSelector('.typing-indicator:not(.hidden)', { timeout: TIMEOUT }).catch(() => {});
  await page.waitForSelector('.typing-indicator.hidden', { timeout: TIMEOUT * 3 }).catch(() => {});
  // 等待新消息渲染
  await page.waitForTimeout(500);
}

/** 发送消息并等待回复 */
async function sendMessage(text) {
  const input = page.locator('#message-input');
  await input.fill(text);
  await page.locator('#btn-send').click();
  // 等待用户消息出现
  await page.waitForSelector('.message.user', { timeout: TIMEOUT });
  await waitForResponse();
}

// =============================================================
// 测试用例
// =============================================================

async function runTests() {
  let passed = 0;
  let failed = 0;

  async function assert(condition, name) {
    if (condition) {
      console.log(`  ✅ ${name}`);
      passed++;
    } else {
      console.log(`  ❌ ${name}`);
      failed++;
    }
  }

  async function assertSelector(selector, name, options = {}) {
    try {
      await page.waitForSelector(selector, { timeout: TIMEOUT, ...options });
      console.log(`  ✅ ${name}`);
      passed++;
    } catch (e) {
      console.log(`  ❌ ${name} — 未找到: ${selector}`);
      failed++;
    }
  }

  console.log('\n========================================');
  console.log('Small Agent — Web UI 交互测试');
  console.log(`Base URL: ${BASE_URL}`);
  console.log('========================================\n');

  // ---------------------------------------------------------
  // TC-01: 页面加载
  // ---------------------------------------------------------
  console.log('[TC-01] 页面加载与健康检查');
  try {
    await page.goto(BASE_URL, { waitUntil: 'networkidle', timeout: TIMEOUT });
    await assertSelector('#app', '应用容器已加载');
    await assertSelector('.sidebar', '左侧栏已加载');
    await assertSelector('.main-area', '主聊天区域已加载');
    await assertSelector('#message-input', '消息输入框已加载');
    await assertSelector('.mode-btn.active', '模式切换按钮已激活');
    const title = await page.locator('.logo').textContent();
    await assert(title.includes('Small Agent'), `页面标题正确: "${title}"`);

    // 检查欢迎消息
    const welcomeMsgs = await page.locator('.message').count();
    await assert(welcomeMsgs > 0, `欢迎消息已显示 (${welcomeMsgs} 条)`);
  } catch (e) {
    console.log(`  ❌ TC-01 失败: ${e.message}`);
    failed++;
  }

  // ---------------------------------------------------------
  // TC-02: 发送消息 (Chat 模式)
  // ---------------------------------------------------------
  console.log('\n[TC-02] 发送聊天消息 (Chat 模式)');
  try {
    const beforeCount = await page.locator('.message').count();
    await sendMessage('你好');
    const afterCount = await page.locator('.message').count();
    await assert(afterCount > beforeCount, `消息数量增加: ${beforeCount} → ${afterCount}`);

    const userMsg = await page.locator('.message.user').last();
    const userText = await userMsg.locator('.message-bubble').textContent();
    await assert(userText.includes('你好'), '用户消息内容正确');

    const assistantMsg = await page.locator('.message.assistant').last();
    const asstText = await assistantMsg.locator('.message-bubble').textContent();
    await assert(asstText.length > 0, 'Agent 回复不为空');
    console.log(`  回复内容: ${asstText.slice(0, 80)}...`);
  } catch (e) {
    console.log(`  ❌ TC-02 失败: ${e.message}`);
    failed++;
  }

  // ---------------------------------------------------------
  // TC-03: 模式切换
  // ---------------------------------------------------------
  console.log('\n[TC-03] 模式切换 (Chat ↔ Expert)');
  try {
    // 切换到 Expert
    await page.locator('#mode-expert').click();
    await page.waitForTimeout(300);
    const expertActive = await page.locator('#mode-expert').evaluate(el => el.classList.contains('active'));
    await assert(expertActive, 'Expert 模式按钮激活');

    const indicator = await page.locator('#mode-indicator').textContent();
    await assert(indicator.includes('Expert'), `模式指示器: "${indicator}"`);

    // 切回 Chat
    await page.locator('#mode-chat').click();
    await page.waitForTimeout(300);
    const chatActive = await page.locator('#mode-chat').evaluate(el => el.classList.contains('active'));
    await assert(chatActive, 'Chat 模式按钮激活');
  } catch (e) {
    console.log(`  ❌ TC-03 失败: ${e.message}`);
    failed++;
  }

  // ---------------------------------------------------------
  // TC-04: 命令补全
  // ---------------------------------------------------------
  console.log('\n[TC-04] / 命令补全');
  try {
    const input = page.locator('#message-input');
    await input.fill('/');
    await page.waitForTimeout(300);
    const hintVisible = await page.locator('#cmd-hint').evaluate(el => !el.classList.contains('hidden'));
    await assert(hintVisible, '输入 / 后命令提示显示');

    const hintItems = await page.locator('.cmd-hint-item').count();
    await assert(hintItems > 0, `命令提示项数量: ${hintItems}`);

    // 点击帮助命令
    const helpItem = page.locator('.cmd-hint-item', { hasText: '/help' }).first();
    if (await helpItem.isVisible()) {
      await helpItem.click();
      const inputValue = await input.inputValue();
      await assert(inputValue.includes('/help'), '点击提示项填充命令');
    }

    await input.fill('');
    await page.waitForTimeout(200);
  } catch (e) {
    console.log(`  ❌ TC-04 失败: ${e.message}`);
    failed++;
  }

  // ---------------------------------------------------------
  // TC-05: /help 命令
  // ---------------------------------------------------------
  console.log('\n[TC-05] /help 系统命令');
  try {
    const beforeCount = await page.locator('.message.assistant').count();
    await sendMessage('/help');
    const afterCount = await page.locator('.message.assistant').count();
    await assert(afterCount > beforeCount, 'Agent 回复了 /help');

    const lastMsg = await page.locator('.message.assistant').last();
    const text = await lastMsg.locator('.message-bubble').textContent();
    await assert(text.includes('帮助'), '帮助回复内容包含 "帮助"');
    await assert(text.includes('/chat'), '帮助回复包含 /chat 命令');
    await assert(text.includes('/expert'), '帮助回复包含 /expert 命令');
  } catch (e) {
    console.log(`  ❌ TC-05 失败: ${e.message}`);
    failed++;
  }

  // ---------------------------------------------------------
  // TC-06: 技能面板
  // ---------------------------------------------------------
  console.log('\n[TC-06] 技能面板');
  try {
    // 打开技能面板
    await page.locator('#btn-toggle-skills').click();
    await page.waitForTimeout(500);
    const panelVisible = await page.locator('#skills-panel').evaluate(el => !el.classList.contains('hidden'));
    await assert(panelVisible, '技能面板已展开');

    // 关闭
    await page.locator('#btn-close-skills').click();
    await page.waitForTimeout(300);
    const panelHidden = await page.locator('#skills-panel').evaluate(el => el.classList.contains('hidden'));
    await assert(panelHidden, '技能面板已关闭');
  } catch (e) {
    console.log(`  ❌ TC-06 失败: ${e.message}`);
    failed++;
  }

  // ---------------------------------------------------------
  // TC-07: 主题切换
  // ---------------------------------------------------------
  console.log('\n[TC-07] 主题切换');
  try {
    const getTheme = () => page.evaluate(() => document.documentElement.getAttribute('data-theme'));
    const initialTheme = await getTheme();
    console.log(`  初始主题: ${initialTheme}`);

    await page.locator('#btn-toggle-theme').click();
    await page.waitForTimeout(300);
    const afterTheme = await getTheme();
    await assert(afterTheme !== initialTheme, `主题已切换: ${initialTheme} → ${afterTheme}`);

    // 切回
    await page.locator('#btn-toggle-theme').click();
  } catch (e) {
    console.log(`  ❌ TC-07 失败: ${e.message}`);
    failed++;
  }

  // ---------------------------------------------------------
  // TC-08: 输入框行为
  // ---------------------------------------------------------
  console.log('\n[TC-08] 输入框行为');
  try {
    const input = page.locator('#message-input');
    const sendBtn = page.locator('#btn-send');

    // 初始状态: 空=禁用
    const initialDisabled = await sendBtn.isDisabled();
    await assert(initialDisabled, '输入框为空时发送按钮禁用');

    // 输入后启用
    await input.fill('test message');
    const enabled = await sendBtn.isEnabled();
    await assert(enabled, '输入内容后发送按钮启用');

    // 检查 placeholder
    const placeholder = await input.getAttribute('placeholder');
    await assert(placeholder.includes('/chat'), `Placeholder 包含提示: "${placeholder}"`);

    await input.clear();
  } catch (e) {
    console.log(`  ❌ TC-08 失败: ${e.message}`);
    failed++;
  }

  // ---------------------------------------------------------
  // TC-09: 新建会话
  // ---------------------------------------------------------
  console.log('\n[TC-09] 新建会话');
  try {
    await page.locator('#btn-new-chat').click();
    await page.waitForTimeout(500);
    const welcomeMsg = await page.locator('.message').first();
    const text = await welcomeMsg.locator('.message-bubble').textContent();
    await assert(text.includes('欢迎使用'), '新建会话后显示欢迎消息');
  } catch (e) {
    console.log(`  ❌ TC-09 失败: ${e.message}`);
    failed++;
  }

  // ---------------------------------------------------------
  // 健康检查 API
  // ---------------------------------------------------------
  console.log('\n[API] 健康检查');
  try {
    const resp = await page.evaluate(async () => {
      const r = await fetch('/api/v1/health');
      return r.json();
    });
    await assert(resp.status === 'ok', `健康检查: status=${resp.status}`);
    await assert(resp.service === 'small-agent', `服务名: ${resp.service}`);
  } catch (e) {
    console.log(`  ❌ API 健康检查失败: ${e.message}`);
    failed++;
  }

  // ---------------------------------------------------------
  // 总结
  // ---------------------------------------------------------
  console.log('\n========================================');
  console.log(`测试完成: ✅ ${passed} 通过, ❌ ${failed} 失败`);
  console.log(`覆盖率: ${(passed / (passed + failed) * 100).toFixed(1)}%`);
  console.log('========================================\n');

  return { passed, failed };
}

// =============================================================
// 入口
// =============================================================

if (require.main === module) {
  (async () => {
    try {
      await setup();
      const result = await runTests();
      await teardown();
      process.exit(result.failed > 0 ? 1 : 0);
    } catch (e) {
      console.error('测试运行异常:', e);
      await teardown();
      process.exit(1);
    }
  })();
}

module.exports = { setup, runTests, teardown };
