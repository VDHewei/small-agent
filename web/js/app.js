/**
 * Small Agent — Web UI 主应用
 * ============================================================
 * 简约风格聊天客户端，支持：
 * - WebSocket 实时双向通信 (自动降级 HTTP)
 * - Chat / Expert 双模式切换
 * - / 命令自动补全
 * - Markdown 消息渲染
 * - 技能面板
 * - 亮/暗主题切换
 * - 多会话管理
 */

(function () {
  'use strict';

  // =============================================================
  // 配置
  // =============================================================
  const CONFIG = {
    wsUrl: `${location.protocol === 'https:' ? 'wss:' : 'ws:'}//${location.host}/api/v1/agent/ws`,
    httpUrl: '/api/v1/agent/chat',
    healthUrl: '/api/v1/health',
    skillsUrl: '/api/v1/agent/skills',
    knowledgeUrl: '/api/v1/knowledge/tree',
    sessionsUrl: '/api/v1/agent/sessions',
    reconnectDelay: 3000,
    maxReconnects: 10,
  };

  // =============================================================
  // 状态
  // =============================================================
  const state = {
    mode: 'chat',             // 'chat' | 'expert'
    sessionId: null,
    tenantId: 'default',
    userId: 'web_user',
    theme: 'dark',
    ws: null,
    wsReconnects: 0,
    wsConnected: false,
    skills: [],
    sessions: [],
    messages: [],
    isSending: false,
  };

  // =============================================================
  // DOM 引用
  // =============================================================
  const $ = (sel) => document.querySelector(sel);
  const $$ = (sel) => document.querySelectorAll(sel);

  const dom = {
    messages: $('#messages'),
    input: $('#message-input'),
    btnSend: $('#btn-send'),
    btnChat: $('#mode-chat'),
    btnExpert: $('#mode-expert'),
    btnTheme: $('#btn-toggle-theme'),
    btnSkills: $('#btn-toggle-skills'),
    btnCloseSkills: $('#btn-close-skills'),
    btnNewChat: $('#btn-new-chat'),
    btnRefreshSkills: $('#btn-refresh-skills'),
    skillsPanel: $('#skills-panel'),
    skillsList: $('#skills-list'),
    skillsSearch: $('#skills-search-input'),
    sessionList: $('#session-list'),
    modeIndicator: $('#mode-indicator'),
    typingIndicator: $('#typing-indicator'),
    cmdHint: $('#cmd-hint'),
    connStatus: $('#connection-status'),
  };

  // =============================================================
  // 工具函数
  // =============================================================

  /** 简单的 Markdown 渲染 (支持代码块/行内代码/粗体/列表/标题/表格) */
  function renderMarkdown(text) {
    // 转义 HTML
    let html = text
      .replace(/&/g, '&amp;')
      .replace(/</g, '&lt;')
      .replace(/>/g, '&gt;');

    // 代码块 (```lang ... ```)
    html = html.replace(/```(\w*)\n?([\s\S]*?)```/g, (_, lang, code) => {
      const langClass = lang ? ` class="language-${lang}"` : '';
      return `<pre><code${langClass}>${escapeHtml(code.trim())}</code></pre>`;
    });

    // 行内代码
    html = html.replace(/`([^`]+)`/g, '<code>$1</code>');

    // 标题
    html = html.replace(/^### (.+)$/gm, '<h3>$1</h3>');
    html = html.replace(/^## (.+)$/gm, '<h2>$1</h2>');
    html = html.replace(/^# (.+)$/gm, '<h1>$1</h1>');

    // 引用
    html = html.replace(/^> (.+)$/gm, '<blockquote>$1</blockquote>');

    // 粗体
    html = html.replace(/\*\*(.+?)\*\*/g, '<strong>$1</strong>');

    // 无序列表
    html = html.replace(/^- (.+)$/gm, '<li>$1</li>');
    html = html.replace(/(<li>.*<\/li>\n?)+/g, '<ul>$&</ul>');

    // 有序列表
    html = html.replace(/^\d+\. (.+)$/gm, '<li>$1</li>');
    html = html.replace(/(?:^<li>.*<\/li>\n?)+/gm, (match) => {
      if (!match.startsWith('<ol>')) return '<ol>' + match + '</ol>';
      return match;
    });

    // 表格
    html = html.replace(/^\|(.+)\|$/gm, (line) => {
      const cells = line.slice(1, -1).split('|').map(c => c.trim());
      if (cells.every(c => /^[-:]+$/.test(c))) return '<tr class="table-divider">';
      return '<tr>' + cells.map(c => `<td>${c}</td>`).join('') + '</tr>';
    });

    // 段落 (连续文本)
    html = html.replace(/\n\n/g, '</p><p>');
    html = '<p>' + html + '</p>';

    // 清理空段落和冗余
    html = html
      .replace(/<p><\/p>/g, '')
      .replace(/<\/ul>\n?<ul>/g, '')
      .replace(/<\/ol>\n?<ol>/g, '');

    return html;
  }

  function escapeHtml(str) {
    return str.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;');
  }

  function formatTime(date) {
    return date.toLocaleTimeString('zh-CN', { hour: '2-digit', minute: '2-digit' });
  }

  function getSessionPreview(session) {
    if (session.summary) return session.summary;
    const msgs = session.messages || [];
    for (const m of msgs) {
      if (m.role === 'user') return m.content.slice(0, 40) + (m.content.length > 40 ? '...' : '');
    }
    return '新会话';
  }

  // =============================================================
  // 消息渲染
  // =============================================================

  function addMessage(role, content, extras = {}) {
    const div = document.createElement('div');
    div.className = `message ${role}`;

    const header = document.createElement('div');
    header.className = 'message-header';
    const avatar = document.createElement('span');
    avatar.className = 'avatar';
    avatar.textContent = role === 'user' ? 'U' : 'A';
    const name = document.createElement('span');
    name.textContent = role === 'user' ? '你' : 'Small Agent';
    const time = document.createElement('span');
    time.style.marginLeft = 'auto';
    time.textContent = formatTime(new Date());
    time.style.fontWeight = '400';
    header.append(avatar, name, time);
    div.appendChild(header);

    const bubble = document.createElement('div');
    bubble.className = 'message-bubble';
    bubble.innerHTML = renderMarkdown(content);
    div.appendChild(bubble);

    // UI 动作徽标
    if (extras.uiActions && extras.uiActions.length > 0) {
      const actionsDiv = document.createElement('div');
      actionsDiv.style.marginTop = '8px';
      for (const action of extras.uiActions) {
        const badge = document.createElement('span');
        badge.className = 'ui-action-badge';
        switch (action.action) {
          case 'PLAY_VIDEO':
            badge.classList.add('video');
            badge.textContent = '▶ 播放视频';
            break;
          case 'SHOW_GUIDE':
            badge.classList.add('guide');
            badge.textContent = '📖 显示指引';
            break;
          case 'HIGHLIGHT_ELEMENT':
            badge.classList.add('highlight');
            badge.textContent = '✨ 高亮元素';
            break;
          default:
            badge.textContent = action.action;
        }
        actionsDiv.appendChild(badge);
      }
      bubble.appendChild(actionsDiv);
    }

    dom.messages.appendChild(div);
    dom.messages.scrollTop = dom.messages.scrollHeight;
    return div;
  }

  function showWelcome() {
    dom.messages.innerHTML = '';
    addMessage('assistant',
      '## 👋 欢迎使用 Small Agent\n\n' +
      '我是您的**智能系统助手**，支持双模式交互：\n\n' +
      '💬 **Chat 模式** — 系统教学、问答、操作指引\n' +
      '🔧 **Expert 模式** — 代码生成、API 调用、系统编程\n\n' +
      '---\n\n' +
      '**快速开始：**\n' +
      '- 输入消息开始对话\n' +
      '- 使用 `/chat` / `/expert` 切换模式\n' +
      '- 使用 `/help` 查看帮助\n' +
      '- 点击右上角 📋 查看可用技能'
    );
  }

  // =============================================================
  // WebSocket 连接
  // =============================================================

  function connectWs() {
    if (state.ws && (state.ws.readyState === WebSocket.OPEN || state.ws.readyState === WebSocket.CONNECTING)) {
      return;
    }

    dom.connStatus.className = 'status-dot connecting';

    const params = new URLSearchParams({
      tenant_id: state.tenantId,
      user_id: state.userId,
      mode: state.mode,
    });
    const url = CONFIG.wsUrl + '?' + params.toString();

    try {
      const ws = new WebSocket(url);
      state.ws = ws;

      ws.onopen = () => {
        state.wsConnected = true;
        state.wsReconnects = 0;
        dom.connStatus.className = 'status-dot connected';
        console.log('[WS] 已连接');
      };

      ws.onmessage = (event) => {
        try {
          const data = JSON.parse(event.data);
          handleWsMessage(data);
        } catch (e) {
          console.error('[WS] 解析失败:', e);
        }
      };

      ws.onclose = () => {
        state.wsConnected = false;
        dom.connStatus.className = 'status-dot disconnected';
        console.log('[WS] 已断开');
        tryReconnect();
      };

      ws.onerror = (e) => {
        console.error('[WS] 错误:', e);
        ws.close();
      };
    } catch (e) {
      console.error('[WS] 创建失败:', e);
      dom.connStatus.className = 'status-dot disconnected';
    }
  }

  function tryReconnect() {
    if (state.wsReconnects >= CONFIG.maxReconnects) {
      console.warn('[WS] 重连次数已达上限');
      return;
    }
    state.wsReconnects++;
    dom.connStatus.className = 'status-dot connecting';
    console.log(`[WS] 将在 ${CONFIG.reconnectDelay}ms 后重连 (${state.wsReconnects}/${CONFIG.maxReconnects})`);
    setTimeout(connectWs, CONFIG.reconnectDelay);
  }

  function handleWsMessage(data) {
    switch (data.type) {
      case 'connected':
        state.sessionId = data.session_id;
        dom.modeIndicator.textContent = data.mode;
        console.log('[WS] 已连接, 会话:', data.session_id);
        break;

      case 'mode_switch':
        dom.modeIndicator.textContent = data.mode;
        addMessage('assistant', data.content || `已切换到 ${data.mode}`);
        break;

      case 'response':
        dom.typingIndicator.classList.add('hidden');
        addMessage('assistant', data.content, {
          uiActions: data.ui_actions || [],
        });
        if (data.session_id) {
          state.sessionId = data.session_id;
        }
        loadSessions();
        break;

      default:
        console.log('[WS] 未知消息:', data);
    }
  }

  function sendWsMessage(text) {
    if (!state.ws || state.ws.readyState !== WebSocket.OPEN) {
      // 降级到 HTTP
      return sendHttpMessage(text);
    }
    state.ws.send(JSON.stringify({ message: text }));
    return true;
  }

  // =============================================================
  // HTTP 降级
  // =============================================================

  async function sendHttpMessage(text) {
    dom.typingIndicator.classList.remove('hidden');
    try {
      const resp = await fetch(CONFIG.httpUrl, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({
          message: text,
          tenant_id: state.tenantId,
          session_id: state.sessionId,
          user_id: state.userId,
          mode: state.mode,
        }),
      });
      const data = await resp.json();
      dom.typingIndicator.classList.add('hidden');
      if (data.success && data.data) {
        addMessage('assistant', data.data.content, {
          uiActions: data.data.ui_actions || [],
        });
        if (data.data.session_id) {
          state.sessionId = data.data.session_id;
        }
        loadSessions();
      } else {
        addMessage('assistant', `错误: ${data.error || '未知错误'}`);
      }
    } catch (e) {
      dom.typingIndicator.classList.add('hidden');
      addMessage('assistant', `⚠️ 网络错误: ${e.message}`);
    }
  }

  // =============================================================
  // 发送消息
  // =============================================================

  async function sendMessage() {
    const text = dom.input.value.trim();
    if (!text || state.isSending) return;

    state.isSending = true;
    dom.btnSend.disabled = true;

    // 添加用户消息
    addMessage('user', text);
    dom.input.value = '';
    dom.input.style.height = 'auto';
    dom.btnSend.disabled = true;

    // 显示打字指示
    dom.typingIndicator.classList.remove('hidden');

    // 处理系统命令
    if (text.startsWith('/')) {
      const cmd = text.toLowerCase();
      if (cmd === '/chat') { switchMode('chat'); state.isSending = false; return; }
      if (cmd === '/expert') { switchMode('expert'); state.isSending = false; return; }
      if (cmd === '/help') {
        dom.typingIndicator.classList.add('hidden');
        addMessage('assistant',
          '## 📖 帮助\n\n' +
          '**系统命令：**\n' +
          '- `/chat` — 切换到 Chat 对话模式\n' +
          '- `/expert` — 切换到 Expert 专家模式\n' +
          '- `/help` — 显示此帮助\n' +
          '- `/exit` — 结束当前会话\n' +
          '**可用技能：**\n' +
          `共 ${state.skills.length} 个技能可用。点击右侧 📋 查看详情。`
        );
        state.isSending = false;
        return;
      }
      if (cmd === '/exit' || cmd === '/quit') {
        dom.typingIndicator.classList.add('hidden');
        addMessage('assistant', '👋 会话已结束。点击「＋」新建会话。');
        state.sessionId = null;
        state.isSending = false;
        return;
      }
    }

    // 发送消息
    sendWsMessage(text);
    state.isSending = false;
  }

  // =============================================================
  // 模式切换
  // =============================================================

  function switchMode(mode) {
    state.mode = mode;
    dom.btnChat.classList.toggle('active', mode === 'chat');
    dom.btnExpert.classList.toggle('active', mode === 'expert');
    dom.modeIndicator.textContent = mode === 'chat' ? 'Chat 模式' : 'Expert 模式';

    // 如果 WS 已连接，发送模式切换
    if (state.ws && state.ws.readyState === WebSocket.OPEN) {
      sendWsMessage(`/${mode}`);
    }
  }

  // =============================================================
  // 命令补全
  // =============================================================

  function showCommandHints(input) {
    const hints = dom.cmdHint;
    if (!input.startsWith('/')) {
      hints.classList.add('hidden');
      return;
    }

    const partial = input.slice(1).toLowerCase();
    const commands = [
      { name: '/chat', desc: '切换到 Chat 模式' },
      { name: '/expert', desc: '切换到 Expert 模式' },
      { name: '/help', desc: '显示帮助信息' },
      { name: '/exit', desc: '结束当前会话' },
    ];

    // 添加技能命令
    for (const skill of state.skills) {
      if (skill.name && skill.name.startsWith('/')) {
        commands.push({ name: skill.name, desc: skill.description || '' });
      }
    }

    const filtered = partial
      ? commands.filter(c => c.name.slice(1).includes(partial))
      : commands;

    if (filtered.length === 0) {
      hints.classList.add('hidden');
      return;
    }

    hints.innerHTML = filtered.map(c =>
      `<div class="cmd-hint-item" data-cmd="${c.name}">
        <span class="cmd-name">${c.name}</span>
        <span class="cmd-desc">${c.desc}</span>
      </div>`
    ).join('');
    hints.classList.remove('hidden');
  }

  // =============================================================
  // API 调用
  // =============================================================

  async function loadSkills() {
    try {
      const resp = await fetch(CONFIG.skillsUrl);
      const data = await resp.json();
      state.skills = data.skills || data || [];
      renderSkills(state.skills);
    } catch (e) {
      console.warn('加载技能失败:', e);
      dom.skillsList.innerHTML = '<div class="loading">加载技能失败</div>';
    }
  }

  function renderSkills(skills) {
    if (!skills || skills.length === 0) {
      dom.skillsList.innerHTML = '<div class="loading">暂无可用技能</div>';
      return;
    }
    dom.skillsList.innerHTML = skills.map(s => `
      <div class="skill-item" data-name="${s.name || ''}">
        <div>
          <span class="skill-name">${s.name || s.id || '未知'}</span>
          ${s.is_favorite ? '<span class="skill-fav">常用</span>' : ''}
        </div>
        <div class="skill-desc">${s.description || '无描述'}</div>
      </div>
    `).join('');
  }

  async function loadSessions() {
    try {
      const resp = await fetch(CONFIG.sessionsUrl + `?tenant_id=${state.tenantId}`);
      const data = await resp.json();
      state.sessions = data.sessions || data || [];
      renderSessions();
    } catch (e) {
      // 静默失败
    }
  }

  function renderSessions() {
    if (!state.sessions || state.sessions.length === 0) {
      dom.sessionList.innerHTML = '<div class="loading" style="padding:20px">暂无会话</div>';
      return;
    }
    dom.sessionList.innerHTML = state.sessions.map(s => `
      <div class="session-item ${s.id === state.sessionId ? 'active' : ''}"
           data-session-id="${s.id}">
        ${getSessionPreview(s)}
      </div>
    `).join('');
  }

  async function checkHealth() {
    try {
      const resp = await fetch(CONFIG.healthUrl);
      const data = await resp.json();
      if (data.status === 'ok') {
        dom.connStatus.className = 'status-dot connected';
      }
    } catch {
      dom.connStatus.className = 'status-dot disconnected';
    }
  }

  // =============================================================
  // 主题切换
  // =============================================================

  function toggleTheme() {
    const html = document.documentElement;
    const isDark = html.getAttribute('data-theme') === 'dark';
    html.setAttribute('data-theme', isDark ? 'light' : 'dark');
    state.theme = isDark ? 'light' : 'dark';
    dom.btnTheme.textContent = isDark ? '☀️' : '🌙';
    localStorage.setItem('agent-theme', state.theme);
  }

  function loadTheme() {
    const saved = localStorage.getItem('agent-theme') || 'dark';
    document.documentElement.setAttribute('data-theme', saved);
    state.theme = saved;
    dom.btnTheme.textContent = saved === 'dark' ? '🌙' : '☀️';
  }

  // =============================================================
  // 自动调整输入框
  // =============================================================

  function autoResize() {
    dom.input.style.height = 'auto';
    dom.input.style.height = Math.min(dom.input.scrollHeight, 150) + 'px';
  }

  // =============================================================
  // 事件绑定
  // =============================================================

  function initEvents() {
    // 发送消息
    dom.btnSend.addEventListener('click', sendMessage);

    dom.input.addEventListener('input', () => {
      autoResize();
      dom.btnSend.disabled = !dom.input.value.trim();
      showCommandHints(dom.input.value);
    });

    dom.input.addEventListener('keydown', (e) => {
      if (e.key === 'Enter' && !e.shiftKey) {
        e.preventDefault();
        sendMessage();
      }
      if (e.key === 'Escape') {
        dom.cmdHint.classList.add('hidden');
      }
    });

    // 命令提示点击
    dom.cmdHint.addEventListener('click', (e) => {
      const item = e.target.closest('.cmd-hint-item');
      if (item) {
        const cmd = item.dataset.cmd;
        dom.input.value = cmd + ' ';
        dom.input.focus();
        dom.cmdHint.classList.add('hidden');
        dom.btnSend.disabled = false;
        autoResize();
      }
    });

    // 模式切换
    dom.btnChat.addEventListener('click', () => switchMode('chat'));
    dom.btnExpert.addEventListener('click', () => switchMode('expert'));

    // 主题切换
    dom.btnTheme.addEventListener('click', toggleTheme);

    // 技能面板
    dom.btnSkills.addEventListener('click', () => {
      dom.skillsPanel.classList.toggle('hidden');
      if (!dom.skillsPanel.classList.contains('hidden')) {
        loadSkills();
      }
    });
    dom.btnCloseSkills.addEventListener('click', () => {
      dom.skillsPanel.classList.add('hidden');
    });

    // 技能搜索
    dom.skillsSearch.addEventListener('input', () => {
      const query = dom.skillsSearch.value.toLowerCase();
      const filtered = state.skills.filter(s =>
        (s.name && s.name.toLowerCase().includes(query)) ||
        (s.description && s.description.toLowerCase().includes(query))
      );
      renderSkills(filtered);
    });

    // 刷新技能
    dom.btnRefreshSkills.addEventListener('click', loadSkills);

    // 新建会话
    dom.btnNewChat.addEventListener('click', () => {
      state.sessionId = null;
      showWelcome();
    });

    // 点击会话项切换到该会话
    dom.sessionList.addEventListener('click', (e) => {
      const item = e.target.closest('.session-item');
      if (item) {
        state.sessionId = item.dataset.sessionId;
        $$('.session-item').forEach(el => el.classList.remove('active'));
        item.classList.add('active');
        addMessage('assistant', `已切换到会话 ${state.sessionId.slice(0, 8)}...`);
      }
    });

    // 点击外部关闭技能面板
    document.addEventListener('click', (e) => {
      if (!dom.skillsPanel.classList.contains('hidden') &&
          !dom.skillsPanel.contains(e.target) &&
          !dom.btnSkills.contains(e.target)) {
        dom.skillsPanel.classList.add('hidden');
      }
    });

    // 窗口焦点恢复时检查连接
    document.addEventListener('visibilitychange', () => {
      if (!document.hidden && !state.wsConnected) {
        connectWs();
      }
    });
  }

  // =============================================================
  // 初始化
  // =============================================================

  function init() {
    loadTheme();
    showWelcome();
    initEvents();
    checkHealth();
    connectWs();
    loadSkills();
    loadSessions();

    // 定期检查健康状态
    setInterval(checkHealth, 30000);
  }

  // 页面加载完成后启动
  if (document.readyState === 'loading') {
    document.addEventListener('DOMContentLoaded', init);
  } else {
    init();
  }

})();
