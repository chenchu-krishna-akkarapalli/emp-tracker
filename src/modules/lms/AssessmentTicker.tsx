import { useState, useEffect } from "react";
import { GlassCard, Chip, KpiTile, AuroraButton, ToastBox, type Toast } from "../../components/ui";
import { transport } from "../../lib/transport";
import type { CourseEnrollmentDto } from "../../types";

const EXAM_QUESTIONS = [
  { id: 1, text: "1. What protocol does the Tauri v2 Desktop client use to communicate with the native Rust core?", options: ["REST API", "Tauri IPC Bridge", "WebSocket", "gRPC"] },
  { id: 2, text: "2. Which encryption standard does the HRMS employ for encrypting employee PII in database columns?", options: ["DES", "Argon2id", "ChaCha20-Poly1305", "MD5"] },
  { id: 3, text: "3. What is the minimum cohort floor required before the Anonymous 360 Feedback module reveals report summaries?", options: ["3 submissions", "5 submissions", "10 submissions", "No minimum floor"] }
];

export function AssessmentTicker() {
  const [enrollments, setEnrollments] = useState<CourseEnrollmentDto[]>([]);
  const [selectedEnrollmentId, setSelectedEnrollmentId] = useState<string | null>(null);
  const [examActive, setExamActive] = useState(false);
  const [timeLeft, setTimeLeft] = useState(600); // 10 minutes in seconds
  const [answers, setAnswers] = useState<Record<number, string>>({});
  const [toast, setToast] = useState<Toast>(null);

  const loadData = async () => {
    try {
      const enr = await transport.getCourseEnrollments();
      setEnrollments(enr);
      if (enr.length > 0 && !selectedEnrollmentId) {
        setSelectedEnrollmentId(enr[0].id.toString());
      }
    } catch (err: any) {
      setToast({ kind: "err", text: err.message || "Failed to load enrollment data." });
    }
  };

  useEffect(() => {
    loadData();
  }, []);

  // Monotonic timer for exam
  useEffect(() => {
    let timer: any;
    if (examActive && timeLeft > 0) {
      timer = setInterval(() => {
        setTimeLeft(prev => prev - 1);
      }, 1000);
    } else if (timeLeft === 0 && examActive) {
      handleSubmitExam();
    }
    return () => clearInterval(timer);
  }, [examActive, timeLeft]);

  const formatTime = (secs: number) => {
    const mins = Math.floor(secs / 60);
    const remain = secs % 60;
    return `${mins < 10 ? "0" : ""}${mins}:${remain < 10 ? "0" : ""}${remain}`;
  };

  const handleStartExam = () => {
    setExamActive(true);
    setTimeLeft(600);
    setAnswers({});
    setToast({ kind: "ok", text: "Exam timer started. You have 10 minutes to complete." });
  };

  const handleSubmitExam = async () => {
    if (!selectedEnrollmentId) return;
    setExamActive(false);
    
    // Simple mock grade: count number of selected answers
    const answeredCount = Object.keys(answers).length;
    const mockScore = Math.round((answeredCount / EXAM_QUESTIONS.length) * 100);

    try {
      const selectedEnr = enrollments.find(e => e.id.toString() === selectedEnrollmentId);
      if (!selectedEnr) return;

      const isPassed = await transport.submitAssessment(Number(selectedEnr.course_id), mockScore);
      setToast({
        kind: isPassed ? "ok" : "err",
        text: `Exam submitted! Score: ${mockScore}%. ${isPassed ? "Congratulations, you passed and completed this path!" : "Verification failed, please review materials and retry."}`
      });
      
      // Complete lesson 4 as a speculative flow
      await transport.completeLesson(4);
      loadData();
    } catch (err: any) {
      setToast({ kind: "err", text: err.message || "Failed to submit assessment." });
    }
  };

  const handleSelectOption = (qId: number, option: string) => {
    setAnswers(prev => ({ ...prev, [qId]: option }));
  };

  const selectedEnrollment = enrollments.find(e => e.id.toString() === selectedEnrollmentId);

  return (
    <div className="max-w-[1100px] space-y-6">
      <div>
        <h1 className="font-display text-xl font-bold text-ink">Assessment Ticker & LMS Locks</h1>
        <p className="text-xs text-dim mt-1">Access native-timed lessons, manage active enrollments, and complete security validation tests.</p>
      </div>

      <div className="grid grid-cols-1 md:grid-cols-3 gap-4">
        <KpiTile label="ENROLLED PATHS" value={`${enrollments.length}`} tone="cyan" />
        <KpiTile label="COMPLETED PATHS" value={`${enrollments.filter(e => e.status === "Completed").length}`} tone="mint" />
        <KpiTile label="ACTIVE EXAMS" value={examActive ? "1 Ticking" : "0 Idle"} tone={examActive ? "rose" : "violet"} />
      </div>

      <ToastBox toast={toast} />

      <div className="grid grid-cols-1 lg:grid-cols-3 gap-6">
        <GlassCard className="p-5 lg:col-span-2 space-y-4">
          {examActive ? (
            <div className="space-y-5">
              <div className="flex justify-between items-center border-b border-line pb-3">
                <span className="text-xs font-bold uppercase tracking-wider text-rose">Monotonic Assessment Timer</span>
                <span className="font-mono text-[15px] font-bold text-rose px-3 py-1 bg-rose/10 rounded-lg animate-pulse">
                  ⏱ {formatTime(timeLeft)}
                </span>
              </div>

              <div className="space-y-4 text-xs">
                {EXAM_QUESTIONS.map((q) => (
                  <div key={q.id} className="space-y-2 border border-line bg-glass/10 p-4 rounded-xl">
                    <div className="font-semibold text-ink leading-relaxed">{q.text}</div>
                    <div className="grid grid-cols-1 md:grid-cols-2 gap-2 mt-2">
                      {q.options.map((opt) => (
                        <button
                          key={opt}
                          onClick={() => handleSelectOption(q.id, opt)}
                          type="button"
                          className={`w-full text-left p-2.5 rounded-lg border text-xs transition-all ${
                            answers[q.id] === opt
                              ? "bg-cyan/15 border-cyan text-cyan"
                              : "bg-glass/10 border-line hover:border-dim text-dim"
                          }`}
                        >
                          {opt}
                        </button>
                      ))}
                    </div>
                  </div>
                ))}
              </div>

              <div className="flex justify-end pt-2">
                <AuroraButton onClick={handleSubmitExam} className="py-2.5 px-5 text-xs">
                  Submit Assessment Answers
                </AuroraButton>
              </div>
            </div>
          ) : (
            <div className="space-y-4">
              <h2 className="text-sm font-bold tracking-wider text-faint uppercase">Lesson Validation & Access Control</h2>
              {selectedEnrollment ? (
                <div className="space-y-4">
                  <div className="bg-glass/10 p-4 rounded-xl border border-line/35 text-xs flex justify-between items-center">
                    <div>
                      <span className="block text-[10px] text-faint uppercase">Active path</span>
                      <span className="font-semibold text-ink">Course ID: {selectedEnrollment.course_id.toString()}</span>
                    </div>
                    <div>
                      <Chip tone={selectedEnrollment.status === "Completed" ? "mint" : "amber"}>
                        {selectedEnrollment.status} ({selectedEnrollment.progress.toFixed(0)}%)
                      </Chip>
                    </div>
                  </div>

                  <div className="space-y-2">
                    <span className="block text-[10px] text-faint uppercase">Course Milestones</span>
                    <div className="border border-line bg-glass/20 rounded-xl p-4 text-xs space-y-3">
                      <div className="flex justify-between items-center text-dim">
                        <span>Milestone 1: Security Handshake & Routing</span>
                        <Chip tone="mint">✓ Completed</Chip>
                      </div>
                      <div className="flex justify-between items-center text-dim">
                        <span>Milestone 2: Database and Ledger Isolation</span>
                        <Chip tone="mint">✓ Completed</Chip>
                      </div>
                      <div className="flex justify-between items-center text-dim border-b border-line/30 pb-3">
                        <span>Milestone 3: Dynamic Permissions</span>
                        <Chip tone="mint">✓ Completed</Chip>
                      </div>
                      <div className="flex justify-between items-center pt-2">
                        <div>
                          <span className="font-semibold text-ink">Milestone 4: Security Final Exam</span>
                          <span className="block text-[10px] text-faint">Requires timed verification ticker.</span>
                        </div>
                        {selectedEnrollment.status === "Completed" ? (
                          <Chip tone="mint">✓ Exam Passed</Chip>
                        ) : (
                          <button
                            onClick={handleStartExam}
                            className="px-3 py-1.5 text-xs font-semibold bg-violet/15 text-violet rounded-lg hover:bg-violet/25 transition-all"
                          >
                            Start Timed Assessment
                          </button>
                        )}
                      </div>
                    </div>
                  </div>
                </div>
              ) : (
                <p className="text-xs text-faint">Select a path from the console to verify milestones.</p>
              )}
            </div>
          )}
        </GlassCard>

        {/* Enrollment selector */}
        <GlassCard className="p-5 space-y-4 h-fit">
          <h2 className="text-sm font-bold tracking-wider text-faint uppercase">My LMS Path Console</h2>
          <div className="space-y-2">
            {enrollments.map((e) => (
              <button
                key={e.id.toString()}
                onClick={() => setSelectedEnrollmentId(e.id.toString())}
                disabled={examActive}
                className={`w-full text-left p-3.5 rounded-xl border text-xs transition-all flex flex-col gap-1.5 ${
                  selectedEnrollmentId === e.id.toString()
                    ? "bg-cyan/10 border-cyan text-ink"
                    : "bg-glass/20 border-line hover:border-dim text-dim disabled:opacity-50"
                }`}
              >
                <span className="font-semibold">Secured HRMS Engineering Path</span>
                <div className="flex justify-between items-center w-full mt-1">
                  <span className="text-[10px] text-faint font-mono">ID: {e.course_id.toString()}</span>
                  <span className="text-[11px] font-mono font-semibold text-cyan">{e.progress.toFixed(0)}%</span>
                </div>
              </button>
            ))}
          </div>
        </GlassCard>
      </div>
    </div>
  );
}
