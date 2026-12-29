/* OmaControl pricing page — payoff slider, schedule, and links to checkout. */
(function () {
  "use strict";

  var GOAL = 24;
  var MIN = 2;
  var MAX = 24;

  var slider = document.getElementById("monthly");
  var amountEl = document.getElementById("monthlyAmount");
  var summaryEl = document.getElementById("monthlySummary");
  var scheduleEl = document.getElementById("schedule");
  var payCountEl = document.getElementById("payCount");
  var payAfterEl = document.getElementById("payAfter");
  var startBtn = document.getElementById("startMonthly");
  var quickButtons = Array.prototype.slice.call(document.querySelectorAll(".quick button"));
  var tableRows = Array.prototype.slice.call(document.querySelectorAll(".payoff tbody tr"));

  var term = {
    plan: document.getElementById("termPlan"),
    paying: document.getElementById("termPaying"),
    payments: document.getElementById("termPayments"),
    owned: document.getElementById("termOwned")
  };

  var current = 4;
  var dateFmt = new Intl.DateTimeFormat("en-GB", { day: "numeric", month: "short", year: "numeric" });

  /* Pay €monthly for n months; the last payment covers what is left of €24. */
  function plan(monthly) {
    var payments = [];
    var months = Math.ceil(GOAL / monthly);
    var last = GOAL - monthly * (months - 1);
    for (var i = 0; i < months - 1; i++) payments.push(monthly);
    payments.push(last);
    return { monthly: monthly, months: months, last: last, payments: payments, total: GOAL };
  }

  function euro(value) {
    return "€" + value;
  }

  function paymentsText(p) {
    if (p.months === 1) return "One payment";
    if (p.last === p.monthly) return p.months + " × " + euro(p.monthly);
    return p.payments.map(euro).join(" + ");
  }

  function ownedDate(months) {
    var now = new Date();
    if (months <= 0) return now;
    var day = now.getDate();
    var target = new Date(now.getFullYear(), now.getMonth() + months, 1);
    var lastDay = new Date(target.getFullYear(), target.getMonth() + 1, 0).getDate();
    target.setDate(Math.min(day, lastDay));
    return target;
  }

  function render() {
    var p = plan(current);
    var percent = ((current - MIN) / (MAX - MIN)) * 100;

    slider.value = String(current);
    slider.style.setProperty("--fill", percent.toFixed(2) + "%");
    slider.setAttribute(
      "aria-valuetext",
      p.months === 1
        ? euro(current) + " once, owned today"
        : euro(current) + " per month, " + p.months + " payments, last one " + euro(p.last)
    );

    amountEl.textContent = euro(current);
    summaryEl.textContent = p.months === 1
      ? "One payment. Owned today, forever."
      : p.months + " months, then it is yours forever.";

    /* Payment blocks: M1..Mn, the last one marked as the month you own it. */
    scheduleEl.textContent = "";
    p.payments.forEach(function (amount, index) {
      var isLast = index === p.payments.length - 1;
      var li = document.createElement("li");
      li.className = "sched" + (isLast ? " sched--last" : "");
      li.setAttribute("aria-label", "Month " + (index + 1) + ": " + euro(amount) + (isLast ? ", you own it" : ""));

      var n = document.createElement("span");
      n.className = "sched__n";
      n.textContent = isLast ? "Own" : "M" + (index + 1);

      var a = document.createElement("span");
      a.className = "sched__amt";
      a.textContent = euro(amount);

      li.appendChild(n);
      li.appendChild(a);
      scheduleEl.appendChild(li);
    });
    scheduleEl.setAttribute(
      "aria-label",
      "Payment schedule: " + paymentsText(p) + ". After the last payment you own it."
    );

    var dateText = p.months === 1 ? "Today" : dateFmt.format(ownedDate(p.months));
    payCountEl.textContent = paymentsText(p);
    payAfterEl.textContent = p.months === 1 ? "Today" : p.months + " months · " + dateText;

    startBtn.textContent = p.months === 1 ? "Pay €24 once" : "Start at " + euro(current) + "/month";
    startBtn.href = p.months === 1
      ? "checkout.html?plan=lifetime"
      : "checkout.html?plan=monthly&m=" + current;

    quickButtons.forEach(function (btn) {
      btn.setAttribute("aria-pressed", Number(btn.getAttribute("data-amount")) === current ? "true" : "false");
    });

    tableRows.forEach(function (row) {
      row.classList.toggle("is-picked", Number(row.getAttribute("data-amount")) === current);
    });

    term.plan.textContent = p.months === 1 ? "lifetime" : "pay at your pace";
    term.paying.textContent = p.months === 1 ? "€24 once" : euro(current) + " / month";
    term.payments.textContent = paymentsText(p);
    term.owned.textContent = p.months === 1 ? "today" : dateText;
  }

  function setMonthly(value) {
    var next = Math.round(Number(value) / 2) * 2;
    current = Math.min(MAX, Math.max(MIN, next));
    render();
  }

  slider.addEventListener("input", function () {
    setMonthly(slider.value);
  });

  quickButtons.forEach(function (btn) {
    btn.addEventListener("click", function () {
      setMonthly(btn.getAttribute("data-amount"));
    });
  });

  render();
})();
