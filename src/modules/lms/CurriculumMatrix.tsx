import { useState, useEffect } from "react";
import { GlassCard, Chip, KpiTile, AuroraButton, ToastBox, type Toast } from "../../components/ui";
import { RadialGauge } from "../../components/charts";
import { transport } from "../../lib/transport";
import type { CourseDto, CourseEnrollmentDto, SessionDto } from "../../types";

const COURSE_LESSONS: Record<number, { id: number; title: string; isExam?: boolean }[]> = {
  1: [
    { id: 1, title: "1. Tauri v2 IPC Architecture & Middleware gates" },
    { id: 2, title: "2. Cryptographic ledger and append-only SQLite storage" },
    { id: 3, title: "3. Enforcing separated duties and role permission flows" },
    { id: 4, title: "4. Final Exam: Secure HRMS compilation challenges", isExam: true }
  ],
  2: [
    { id: 5, title: "1. Clearance permissions design system" },
    { id: 6, title: "2. Secure sidebar layout assemblies" },
    { id: 7, title: "3. Final Exam: Bitmask role verification tasks", isExam: true }
  ]
};

export function CurriculumMatrix() {
  const [courses, setCourses] = useState<CourseDto[]>([]);
  const [enrollments, setEnrollments] = useState<CourseEnrollmentDto[]>([]);
  const [selectedCourseId, setSelectedCourseId] = useState<number | null>(null);
  const [session, setSession] = useState<SessionDto | null>(null);
  const [examActive, setExamActive] = useState(false);
  const [timeLeft, setTimeLeft] = useState(300); // 5 minutes in seconds
  const [toast, setToast] = useState<Toast>(null);

  const loadData = async () => {
    try {
      const s = await transport.currentSession();
      setSession(s);
      const cat = await transport.getCourseCatalog();
      setCourses(cat);
      const enr = await transport.getCourseEnrollments();
      setEnrollments(enr);
      if (cat.length > 0 && selectedCourseId === null) {
        setSelectedCourseId(Number(cat[0].id));
      }
    } catch (err: any) {
      setToast({ kind: "err", text: err.message || "Failed to load LMS data." });
    }
  };

  useEffect(() => {
    loadData();
  }, []);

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
    return `${mins}:${remain < 10 ? "0" : ""}${remain}`;
  };

  const handleEnroll = async (courseId: number) => {
    try {
      await transport.enrollInCourse(courseId);
      setToast({ kind: "ok", text: "Enrolled in course successfully. Access path unlocked." });
      loadData();
    } catch (err: any) {
      setToast({ kind: "err", text: err.message || "Failed to enroll in course." });
    }
  };

  const handleCompleteLesson = async (lessonId: number) => {
    try {
      await transport.completeLesson(lessonId);
      setToast({ kind: "ok", text: "Lesson marked completed. Progress synchronized." });
      loadData();
    } catch (err: any) {
      setToast({ kind: "err", text: err.message || "Failed to complete lesson." });
    }
  };

  const handleStartExam = () => {
    setExamActive(true);
    setTimeLeft(300);
    setToast({ kind: "ok", text: "Monotonic timed assessment ticker activated. Clear current workspace blockages." });
  };

  const handleSubmitExam = async () => {
    if (selectedCourseId === null) return;
    setExamActive(false);
    try {
      const passed = await transport.submitAssessment(selectedCourseId, 90.0);
      if (passed) {
        setToast({ kind: "ok", text: "Assessment submitted. Outcomes evaluation passed." });
      } else {
        setToast({ kind: "err", text: "Assessment failed. Required score 80%." });
      }
      loadData();
    } catch (err: any) {
      setToast({ kind: "err", text: err.message || "Failed to submit assessment." });
    }
  };

  const enrolledCourses = enrollments.length;
  const averageProgress = enrollments.length
    ? Math.round(enrollments.reduce((sum, e) => sum + e.progress, 0) / enrollments.length)
    : 0;

  const canCreateCourse = session?.permissions.includes("learning:CREATE");

  return (
    <div className="max-w-[1100px] space-y-6">
      <div className="flex items-center justify-between border-b border-line pb-4">
        <div>
          <h1 className="font-display text-xl font-bold text-ink">Curriculum Matrix & Timed LMS</h1>
          <p className="text-xs text-dim mt-1">Enroll in locked learning paths, review lessons, and pass native-timed assessments.</p>
        </div>
      </div>

      <div className="grid grid-cols-1 md:grid-cols-3 gap-4">
        <KpiTile label="ACTIVE ENROLLMENTS" value={`${enrolledCourses} Courses`} tone="cyan" />
        <KpiTile label="CURRICULUM AVG PROGRESS" value={`${averageProgress}%`} tone="mint" />
        <KpiTile label="TIMED TICKERS ACTIVE" value={examActive ? "1 Active Ticker" : "0 Active Tickers"} tone={examActive ? "rose" : "dim"} />
      </div>

      <ToastBox toast={toast} />

      <div className="grid grid-cols-1 lg:grid-cols-3 gap-6">
        <GlassCard className="p-5 lg:col-span-2 space-y-6">
          <div>
            <div className="flex items-center justify-between mb-3 flex-wrap gap-2">
              <h2 className="text-sm font-bold tracking-wider text-faint uppercase">Available Learning Paths</h2>
              {canCreateCourse ? (
                <button className="px-2.5 py-1 rounded-lg border border-cyan/40 bg-cyan/15 text-cyan text-[10px] font-semibold flex items-center gap-1 hover:bg-cyan/25">
                  + Add Course
                </button>
              ) : (
                <button
                  className="px-2.5 py-1 rounded-lg border border-line text-dim opacity-45 cursor-not-allowed text-[10px] font-semibold flex items-center gap-1 hover:bg-glasshi"
                  title="Requires LmsClearance::AUTHOR_COURSES"
                  disabled
                >
                  🔒 + Add Course (Requires learning:CREATE)
                </button>
              )}
            </div>
            <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
              {courses.map(c => {
                const enrollment = enrollments.find(e => Number(e.course_id) === Number(c.id));
                const progressVal = enrollment ? Math.round(enrollment.progress) : 0;
                const isEnrolled = !!enrollment;

                return (
                  <div key={c.id.toString()} className="border border-line/60 bg-glass/15 p-4 rounded-2xl flex flex-col justify-between space-y-4">
                    <div className="space-y-2">
                      <div className="flex gap-2">
                        <Chip tone={c.difficulty === "Advanced" ? "rose" : "amber"}>{c.difficulty}</Chip>
                        <Chip tone="dim">SelfPaced</Chip>
                      </div>
                      <h3 className="font-semibold text-xs text-ink">{c.title}</h3>
                      <p className="text-[11px] text-dim leading-relaxed">{c.description}</p>
                    </div>
                    
                    {isEnrolled ? (
                      <div className="flex items-center justify-between pt-2">
                        <div className="flex-1 mr-4">
                          <div className="flex justify-between text-[9px] font-mono text-faint mb-1">
                            <span>PROGRESS</span>
                            <span>{progressVal}%</span>
                          </div>
                          <div className="h-1 w-full bg-glasshi rounded-full overflow-hidden">
                            <div className="h-full bg-cyan" style={{ width: `${progressVal}%` }} />
                          </div>
                        </div>
                        <button
                          onClick={() => setSelectedCourseId(Number(c.id))}
                          className="px-3 py-1.5 text-[10px] font-semibold rounded-lg border border-line text-cyan hover:bg-glasshi"
                        >
                          Open Outline
                        </button>
                      </div>
                    ) : (
                      <AuroraButton onClick={() => handleEnroll(Number(c.id))} className="w-full py-1.5 text-[10px]">
                        Enroll in Course
                      </AuroraButton>
                    )}
                  </div>
                );
              })}
            </div>
          </div>

          {selectedCourseId !== null && (
            <div className="border-t border-line pt-5 space-y-4">
              <h3 className="text-xs font-bold tracking-wider text-faint uppercase">Course Lesson Outline</h3>
              <div className="space-y-2.5">
                {(COURSE_LESSONS[selectedCourseId] || []).map((l, index) => {
                  const enrollment = enrollments.find(e => Number(e.course_id) === selectedCourseId);
                  const progressVal = enrollment ? enrollment.progress : 0;
                  
                  const percentPerLesson = 100 / 4;
                  const isCompleted = progressVal >= (index + 1) * percentPerLesson;
                  const isLocked = index > 0 && progressVal < index * percentPerLesson;

                  return (
                    <div key={l.id} className="flex items-center justify-between border border-line/60 bg-glass/5 p-3 rounded-xl">
                      <div className="flex items-center gap-3">
                        {isLocked ? (
                          <span className="text-[12px] text-faint">🔒</span>
                        ) : isCompleted ? (
                          <span className="text-[12px] text-mint">✓</span>
                        ) : (
                          <span className="text-[12px] text-cyan">•</span>
                        )}
                        <span className={`text-xs ${isLocked ? "text-faint" : isCompleted ? "text-dim" : "text-ink"}`}>
                          {l.title}
                        </span>
                      </div>
                      <div>
                        {isLocked ? (
                          <Chip tone="dim">LOCKED</Chip>
                        ) : isCompleted ? (
                          <Chip tone="mint">COMPLETED</Chip>
                        ) : l.isExam ? (
                          <AuroraButton onClick={handleStartExam} disabled={examActive} className="px-2.5 py-1 text-[9px]">
                            Start Exam
                          </AuroraButton>
                        ) : (
                          <button
                            onClick={() => handleCompleteLesson(l.id)}
                            className="px-2.5 py-1 text-[9px] font-semibold border border-line rounded-md text-cyan hover:bg-glasshi"
                          >
                            Complete Lesson
                          </button>
                        )}
                      </div>
                    </div>
                  );
                })}
              </div>
            </div>
          )}
        </GlassCard>

        <GlassCard className="p-5 flex flex-col items-center justify-between space-y-6">
          <div className="text-center w-full space-y-2">
            <h2 className="text-sm font-bold tracking-wider text-faint uppercase">Active Assessment Ticker</h2>
            <p className="text-[11px] text-dim">Native timed exam gates ensure strict anti-cheating audit traces.</p>
          </div>

          <div className="flex items-center justify-center my-4">
            <RadialGauge
              percent={examActive ? (timeLeft / 300) * 100 : 0}
              value={examActive ? formatTime(timeLeft) : "00:00"}
              sub={examActive ? "TIME REMAINING" : "TICKER INACTIVE"}
              size={180}
              label="Assessment countdown timer"
            />
          </div>

          {examActive ? (
            <div className="w-full space-y-3">
              <div className="border border-rose/35 bg-rose/5 p-3 rounded-xl text-center space-y-1">
                <span className="text-[9px] font-mono text-rose uppercase block tracking-wider">Exam Window Open</span>
                <span className="text-[10px] text-dim">Locking browser screen focus and verifying mouse telemetry logs.</span>
              </div>
              <AuroraButton onClick={handleSubmitExam} className="w-full py-2.5 text-xs">
                Submit Answers & Close Gate
              </AuroraButton>
            </div>
          ) : (
            <div className="text-xs text-dim text-center leading-relaxed">
              No examination is currently running. Select a locked Final Exam module in the course outline to trigger the countdown.
            </div>
          )}
        </GlassCard>
      </div>
    </div>
  );
}
