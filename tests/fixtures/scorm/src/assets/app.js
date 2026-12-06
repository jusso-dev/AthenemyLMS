(function () {
  var api = window.API;
  var status = document.getElementById("status");
  if (!api) { status.textContent = "SCORM API not found."; return; }
  api.LMSInitialize("");
  var visits = Number(api.LMSGetValue("cmi.suspend_data") || "0") + 1;
  api.LMSSetValue("cmi.suspend_data", String(visits));
  api.LMSSetValue("cmi.core.lesson_location", "page-1");
  if (api.LMSGetValue("cmi.core.lesson_status") === "not attempted") api.LMSSetValue("cmi.core.lesson_status", "incomplete");
  api.LMSCommit("");
  status.textContent = "Visit " + visits + ". Status: " + api.LMSGetValue("cmi.core.lesson_status");
  document.getElementById("complete").addEventListener("click", function () {
    api.LMSSetValue("cmi.core.score.raw", "90");
    api.LMSSetValue("cmi.core.lesson_status", "passed");
    api.LMSSetValue("cmi.core.session_time", "00:05:00");
    api.LMSFinish("");
    status.textContent = "Completed. You can return to your course.";
  });
})();
