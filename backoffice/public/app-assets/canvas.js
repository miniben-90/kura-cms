/* Text editor canvas: runs INSIDE the theme page (iframe, same origin), without dependencies.
 * Talks with the editor through postMessage; only communicates with the same-origin parent window.
 * The server sends the blocks' HTML (`edit` rendering); this script makes it editable in place. */
(function () {
  "use strict";
  var parentWin = window.parent;
  if (!parentWin || parentWin === window) return;
  var ORIGIN = window.location.origin;
  var MIME = "application/x-kura-block";

  var selectedId = null;
  var lastRange = null;
  var toolbar = null;
  var dropline = null;
  // Limited editing (the editor on a phone): the text of the blocks only; no block toolbar (move, duplicate, delete) nor drop.
  var limited = false;

  function body() {
    return document.querySelector("[data-kura-body]");
  }
  function send(msg) {
    msg.kura = 1;
    parentWin.postMessage(msg, ORIGIN);
  }
  function blocks() {
    var b = body();
    return b ? Array.prototype.slice.call(b.querySelectorAll("[data-block]")) : [];
  }
  function blockOf(node) {
    var el = node && node.nodeType === 3 ? node.parentNode : node;
    return el && el.closest ? el.closest("[data-block]") : null;
  }
  function blockEl(id) {
    var all = blocks();
    for (var i = 0; i < all.length; i++) if (all[i].getAttribute("data-block") === id) return all[i];
    return null;
  }
  function fieldOf(node) {
    var el = node && node.nodeType === 3 ? node.parentNode : node;
    return el && el.closest ? el.closest("[data-field]") : null;
  }

  // ---- Rendering and selection ---------------------------------------------------

  function makeEditable() {
    var fields = document.querySelectorAll("[data-kura-body] [data-field]");
    for (var i = 0; i < fields.length; i++) {
      var f = fields[i];
      f.setAttribute("contenteditable", f.hasAttribute("data-plain") ? "plaintext-only" : "true");
      if (f.contentEditable === "inherit") f.setAttribute("contenteditable", "true");
      f.setAttribute("spellcheck", "true");
    }
    var links = document.querySelectorAll("[data-kura-body] a");
    for (var j = 0; j < links.length; j++) links[j].setAttribute("tabindex", "-1");
  }

  function markSelected() {
    var all = blocks();
    for (var i = 0; i < all.length; i++) {
      all[i].classList.toggle("kura-selected", all[i].getAttribute("data-block") === selectedId);
    }
    placeToolbar();
  }

  function render(html, id, focus) {
    var b = body();
    if (!b) return;
    var y = window.scrollY;
    b.innerHTML = html;
    selectedId = id;
    makeEditable();
    markSelected();
    window.scrollTo(window.scrollX, y);
    if (focus) focusBlock(focus.id, focus.atStart);
  }

  function focusBlock(id, atStart) {
    var el = blockEl(id);
    if (!el) return;
    var f = el.matches("[data-field]") ? el : el.querySelector("[data-field]");
    if (!f) return;
    f.focus();
    var sel = window.getSelection();
    var r = document.createRange();
    r.selectNodeContents(f);
    r.collapse(atStart);
    sel.removeAllRanges();
    sel.addRange(r);
  }

  function select(id, notify) {
    if (selectedId === id) return;
    selectedId = id;
    markSelected();
    if (notify) send({ t: "select", id: id });
  }

  function scrollTo(id) {
    var el = blockEl(id);
    if (!el) return;
    var r = el.getBoundingClientRect();
    if (r.top < 60 || r.bottom > window.innerHeight - 20) {
      window.scrollTo(window.scrollX, window.scrollY + r.top - 80);
    }
  }

  function updateTitle(value) {
    var el = document.querySelector('[data-title]');
    if (el) {
      el.textContent = value;
    }
  }

  // ---- Toolbar of the selected block ---------------------------------------

  function buildToolbar() {
    toolbar = document.createElement("div");
    toolbar.className = "kura-toolbar";
    toolbar.setAttribute("contenteditable", "false");
    toolbar.innerHTML =
      '<span class="kura-handle" draggable="true" title="Drag to move">⠿</span>' +
      '<button type="button" data-act="up" title="Move up">↑</button>' +
      '<button type="button" data-act="down" title="Move down">↓</button>' +
      '<button type="button" data-act="duplicate" title="Duplicate">⧉</button>' +
      '<button type="button" data-act="delete" title="Delete" class="kura-danger">✕</button>';
    document.body.appendChild(toolbar);
    toolbar.addEventListener("mousedown", function (e) {
      if (e.target.tagName === "BUTTON") e.preventDefault();
    });
    toolbar.addEventListener("click", function (e) {
      var act = e.target && e.target.getAttribute && e.target.getAttribute("data-act");
      if (act && selectedId) send({ t: "action", id: selectedId, action: act });
    });
    toolbar.querySelector(".kura-handle").addEventListener("dragstart", function (e) {
      if (!selectedId) return e.preventDefault();
      e.dataTransfer.setData(MIME, "move:" + selectedId);
      e.dataTransfer.effectAllowed = "move";
      var el = blockEl(selectedId);
      if (el) el.classList.add("kura-dragging");
    });
    toolbar.querySelector(".kura-handle").addEventListener("dragend", clearDrag);
  }

  function placeToolbar() {
    if (!toolbar) buildToolbar();
    var el = selectedId && !limited ? blockEl(selectedId) : null;
    if (!el) {
      toolbar.classList.remove("kura-on");
      return;
    }
    var r = el.getBoundingClientRect();
    toolbar.classList.add("kura-on");
    toolbar.style.top = Math.max(window.scrollY + 4, window.scrollY + r.top - toolbar.offsetHeight - 6) + "px";
    toolbar.style.left = Math.max(4, window.scrollX + r.right - toolbar.offsetWidth) + "px";
  }

  // ---- Reading fields ----------------------------------------------------------

  function clean(html) {
    var h = html.replace(/<br\s*\/?>\s*$/i, "");
    return h === "<br>" ? "" : h;
  }

  function fieldValue(f) {
    if (f.getAttribute("data-field") === "items") {
      var out = [];
      var lis = f.querySelectorAll(":scope > li");
      for (var i = 0; i < lis.length; i++) out.push(clean(lis[i].innerHTML));
      return out;
    }
    if (f.hasAttribute("data-plain")) return f.textContent || "";
    return clean(f.innerHTML);
  }

  /* The browser may slip `style="…"` into the edited text (Enter, merge, formatting): the CSP rejects them and the server
   * would strip them anyway. They are removed as soon as they appear. */
  function scrub(f) {
    var styled = f.querySelectorAll("[style]");
    for (var i = 0; i < styled.length; i++) styled[i].removeAttribute("style");
    var spans = f.querySelectorAll("span:not([class]):not([style])");
    for (var j = 0; j < spans.length; j++) {
      if (!spans[j].attributes.length && spans[j].parentNode) {
        while (spans[j].firstChild) spans[j].parentNode.insertBefore(spans[j].firstChild, spans[j]);
        spans[j].parentNode.removeChild(spans[j]);
      }
    }
  }

  function reportField(f) {
    var b = blockOf(f);
    if (!b) return;
    scrub(f);
    if (!(f.textContent || "").length && f.getAttribute("data-field") !== "items" && f.innerHTML === "<br>") f.innerHTML = "";
    send({ t: "field", id: b.getAttribute("data-block"), field: f.getAttribute("data-field"), value: fieldValue(f) });
  }

  // ---- Events ---------------------------------------------------------------------

  document.addEventListener("click", function (e) {
    var a = e.target.closest && e.target.closest("a");
    if (a) e.preventDefault();
    if (toolbar && toolbar.contains(e.target)) return;
    var b = blockOf(e.target);
    if (b) select(b.getAttribute("data-block"), true);
    else if (!e.target.closest("[data-kura-body]")) select(null, true);
  });
  document.addEventListener("submit", function (e) {
    e.preventDefault();
  });

  document.addEventListener("focusin", function (e) {
    var b = blockOf(e.target);
    if (b) select(b.getAttribute("data-block"), true);
  });

  document.addEventListener("input", function (e) {
    var f = fieldOf(e.target);
    if (f) reportField(f);
  });

  document.addEventListener("selectionchange", function () {
    var s = window.getSelection();
    if (s && s.rangeCount && fieldOf(s.anchorNode)) lastRange = s.getRangeAt(0).cloneRange();
  });

  document.addEventListener("paste", function (e) {
    var f = fieldOf(e.target);
    if (!f) return;
    e.preventDefault();
    var text = (e.clipboardData && e.clipboardData.getData("text/plain")) || "";
    if (f.getAttribute("data-field") !== "items" && f.tagName !== "UL" && f.tagName !== "OL") text = text.replace(/\r?\n+/g, " ");
    document.execCommand("insertText", false, text);
  });

  function caretParts(f) {
    var s = window.getSelection();
    if (!s.rangeCount) return null;
    var r = s.getRangeAt(0);
    var pre = document.createRange();
    pre.selectNodeContents(f);
    pre.setEnd(r.startContainer, r.startOffset);
    var post = document.createRange();
    post.selectNodeContents(f);
    post.setStart(r.endContainer, r.endOffset);
    function ser(range) {
      var d = document.createElement("div");
      d.appendChild(range.cloneContents());
      return clean(d.innerHTML);
    }
    return { before: ser(pre), after: ser(post) };
  }

  document.addEventListener("keydown", function (e) {
    var mod = e.ctrlKey || e.metaKey;
    if (mod && !e.altKey) {
      var k = e.key.toLowerCase();
      if (k === "z") {
        e.preventDefault();
        return send({ t: "key", key: e.shiftKey ? "redo" : "undo" });
      }
      if (k === "y") {
        e.preventDefault();
        return send({ t: "key", key: "redo" });
      }
      if (k === "s") {
        e.preventDefault();
        return send({ t: "key", key: "save" });
      }
    }
    var f = fieldOf(e.target);
    if (!f) return;
    var block = blockOf(f);
    var kind = f.getAttribute("data-field");
    if (e.key === "Enter" && !e.shiftKey && !mod) {
      var tag = block ? block.tagName : "";
      if (kind === "items") return; // new list item: native behavior
      if (tag === "P" && block === f) {
        e.preventDefault();
        var parts = caretParts(f);
        if (parts) send({ t: "split", id: block.getAttribute("data-block"), before: parts.before, after: parts.after });
        return;
      }
      if (f.hasAttribute("data-plain") || /^H[1-6]$/.test(tag)) e.preventDefault();
    }
    if (e.key === "Backspace" && block === f && f.tagName === "P" && !(f.textContent || "").length) {
      e.preventDefault();
      send({ t: "remove-empty", id: block.getAttribute("data-block") });
    }
  });

  window.addEventListener("scroll", placeToolbar, { passive: true });
  window.addEventListener("resize", placeToolbar);

  // ---- Drag and drop ------------------------------------------------------------------

  function dropTarget(y) {
    var all = blocks();
    for (var i = 0; i < all.length; i++) {
      var r = all[i].getBoundingClientRect();
      if (y < r.top + r.height / 2) return { before: all[i].getAttribute("data-block"), top: r.top };
    }
    var last = all[all.length - 1];
    return { before: null, top: last ? last.getBoundingClientRect().bottom : 20 };
  }

  function clearDrag() {
    if (dropline) dropline.classList.remove("kura-on");
    var all = blocks();
    for (var i = 0; i < all.length; i++) all[i].classList.remove("kura-dragging");
  }

  document.addEventListener("dragover", function (e) {
    var types = e.dataTransfer && e.dataTransfer.types;
    if (limited || !types || Array.prototype.indexOf.call(types, MIME) < 0) return;
    e.preventDefault();
    e.dataTransfer.dropEffect = "move";
    if (!dropline) {
      dropline = document.createElement("div");
      dropline.className = "kura-dropline";
      document.body.appendChild(dropline);
    }
    var t = dropTarget(e.clientY);
    var b = body();
    var br = b ? b.getBoundingClientRect() : { left: 20, width: window.innerWidth - 40 };
    dropline.classList.add("kura-on");
    dropline.style.top = window.scrollY + t.top - 2 + "px";
    dropline.style.left = window.scrollX + br.left + "px";
    dropline.style.width = br.width + "px";
  });

  document.addEventListener("dragleave", function (e) {
    if (e.relatedTarget === null && dropline) dropline.classList.remove("kura-on");
  });

  document.addEventListener("drop", function (e) {
    var data = e.dataTransfer && e.dataTransfer.getData(MIME);
    if (!data || limited) return;
    e.preventDefault();
    var t = dropTarget(e.clientY);
    clearDrag();
    var i = data.indexOf(":");
    var kind = data.slice(0, i);
    var rest = data.slice(i + 1);
    if (kind === "new") send({ t: "drop", kind: "new", type: rest, before: t.before });
    else if (kind === "move") send({ t: "drop", kind: "move", id: rest, before: t.before });
  });

  // ---- Messages from the editor ---------------------------------------------------------------

  window.addEventListener("message", function (e) {
    if (e.source !== parentWin || e.origin !== ORIGIN) return;
    var m = e.data;
    if (!m || m.kura !== 1) return;
    if (m.t === "render" && typeof m.html === "string") {
      render(m.html, typeof m.selectedId === "string" ? m.selectedId : null, m.focus);
    } else if (m.t === "select") {
      selectedId = typeof m.id === "string" ? m.id : null;
      markSelected();
      if (selectedId) scrollTo(selectedId);
    } else if (m.t === "focus" && typeof m.id === "string") {
      focusBlock(m.id, !!m.atStart);
    } else if (m.t === "exec") {
      var allowed = ["bold", "italic", "underline", "strikeThrough", "removeFormat", "createLink", "unlink"];
      if (allowed.indexOf(m.command) < 0) return;
      if (lastRange) {
        var f = fieldOf(lastRange.startContainer);
        if (f && !f.hasAttribute("data-plain")) {
          f.focus();
          var s = window.getSelection();
          s.removeAllRanges();
          s.addRange(lastRange);
          document.execCommand(m.command, false, typeof m.value === "string" ? m.value : null);
          reportField(f);
        }
      }
    } else if (m.t === "title" && typeof m.value === "string") {
      updateTitle(m.value);
    } else if (m.t === "mode") {
      limited = m.limited === true;
      document.documentElement.classList.toggle("kura-limited", limited);
      placeToolbar();
    }
  });

  try {
    document.execCommand("styleWithCSS", false, false);
  } catch (e) {}
  makeEditable();
  send({ t: "ready" });
})();
