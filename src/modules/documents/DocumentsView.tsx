import { useEffect, useState } from "react";
import {
  AuroraButton,
  Chip,
  GlassCard,
  KpiTile,
  ToastBox,
  type Toast,
  GhostButton,
} from "../../components/ui";
import { transport } from "../../lib/transport";
import type { SecureDocumentDto } from "../../types";

export function DocumentsView() {
  const [employeeId, setEmployeeId] = useState("");
  const [documents, setDocuments] = useState<SecureDocumentDto[]>([]);
  const [selectedDoc, setSelectedDoc] = useState<SecureDocumentDto | null>(null);
  const [signatureText, setSignatureText] = useState("");
  const [toast, setToast] = useState<Toast>(null);
  const [loading, setLoading] = useState(false);
  const [signing, setSigning] = useState(false);
  const [actioning, setActioning] = useState<string | null>(null);

  // Form states (Create & Update)
  const [showForm, setShowForm] = useState(false);
  const [editingDoc, setEditingDoc] = useState<SecureDocumentDto | null>(null);
  const [title, setTitle] = useState("");
  const [docType, setDocType] = useState("Policy");
  const [fileHash, setFileHash] = useState("");
  const [docStatus, setDocStatus] = useState("Draft");
  const [docSignature, setDocSignature] = useState("");

  const init = async () => {
    const sess = await transport.currentSession();
    if (sess) {
      setEmployeeId(sess.employee_id.toString());
      await loadDocuments(sess.employee_id.toString());
    }
  };

  const loadDocuments = async (empId: string) => {
    if (!empId) return;
    setLoading(true);
    try {
      const data = await transport.getSecureDocuments(empId);
      setDocuments(data);
      if (data.length > 0) {
        if (!selectedDoc || !data.some((d) => d.id === selectedDoc.id)) {
          setSelectedDoc(data[0]);
        } else {
          const updated = data.find((d) => d.id === selectedDoc.id);
          if (updated) setSelectedDoc(updated);
        }
      } else {
        setSelectedDoc(null);
      }
    } catch (e) {
      setToast({ kind: "err", text: (e as Error).message });
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    init().catch(() => {});
  }, []);

  const handleSign = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!selectedDoc || !signatureText.trim()) {
      setToast({ kind: "err", text: "Signature cannot be empty." });
      return;
    }
    setSigning(true);
    setToast(null);
    try {
      const formattedSig = `SIG-SHA256(${selectedDoc.file_hash.substring(0, 8)})-${signatureText.trim().toUpperCase()}`;
      await transport.applyCryptographicSignature(selectedDoc.id, formattedSig);
      setToast({
        kind: "ok",
        text: `Document e-signed successfully! Signature logged: ${formattedSig}`,
      });
      setSignatureText("");
      await loadDocuments(employeeId);
    } catch (e) {
      setToast({ kind: "err", text: (e as Error).message });
    } finally {
      setSigning(false);
    }
  };

  const handleCreateOrUpdate = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!title || !fileHash) {
      setToast({ kind: "err", text: "Please enter title and file hash." });
      return;
    }
    setActioning("form-submit");
    setToast(null);
    try {
      if (editingDoc) {
        const sigVal = docSignature.trim() ? docSignature.trim() : null;
        await transport.updateSecureDocument(editingDoc.id, title, docType, fileHash, sigVal, docStatus);
        setToast({ kind: "ok", text: "Document updated successfully." });
      } else {
        const id = await transport.createSecureDocument(employeeId, title, docType, fileHash);
        setToast({ kind: "ok", text: `Document registered successfully. ID: ${id}` });
      }
      resetForm();
      await loadDocuments(employeeId);
    } catch (e) {
      setToast({ kind: "err", text: (e as Error).message });
    } finally {
      setActioning(null);
    }
  };

  const handleDelete = async (docId: bigint | string) => {
    if (!confirm("Are you sure you want to delete this document from the vault?")) return;
    setActioning(`delete-${docId.toString()}`);
    setToast(null);
    try {
      await transport.deleteSecureDocument(docId);
      setToast({ kind: "ok", text: "Document deleted successfully." });
      if (selectedDoc?.id.toString() === docId.toString()) setSelectedDoc(null);
      await loadDocuments(employeeId);
    } catch (e) {
      setToast({ kind: "err", text: (e as Error).message });
    } finally {
      setActioning(null);
    }
  };

  const openCreateForm = () => {
    resetForm();
    setShowForm(true);
  };

  const openEditForm = (d: SecureDocumentDto) => {
    setEditingDoc(d);
    setTitle(d.title);
    setDocType(d.document_type);
    setFileHash(d.file_hash);
    setDocStatus(d.status);
    setDocSignature(d.signature ?? "");
    setShowForm(true);
  };

  const resetForm = () => {
    setEditingDoc(null);
    setTitle("");
    setDocType("Policy");
    setFileHash("");
    setDocStatus("Draft");
    setDocSignature("");
    setShowForm(false);
  };

  const signedCount = documents.filter((d) => d.status === "Signed").length;
  const draftCount = documents.filter((d) => d.status === "Draft").length;

  return (
    <div className="max-w-[1100px] space-y-6">
      <div className="grid grid-cols-1 md:grid-cols-3 gap-4">
        <KpiTile
          label="SECURE DOCUMENTS"
          value={String(documents.length)}
          aux={<Chip tone="dim">encrypted vault store</Chip>}
        />
        <KpiTile
          label="PENDING SIGNATURE"
          value={String(draftCount)}
          tone="amber"
          aux={<Chip tone="amber">e-sign required</Chip>}
        />
        <KpiTile
          label="SIGNED DOCUMENTS"
          value={String(signedCount)}
          tone="mint"
          aux={<Chip tone="mint">cryptographically verified</Chip>}
        />
      </div>

      <ToastBox toast={toast} />

      {showForm && (
        <GlassCard className="p-5 border border-cyan/35 bg-cyan/5">
          <h3 className="font-display text-[15px] font-semibold text-ink mb-4">
            {editingDoc ? "Edit Vault Document Properties" : "Register Document in Secure Vault"}
          </h3>
          <form onSubmit={handleCreateOrUpdate} className="grid grid-cols-1 md:grid-cols-2 gap-4">
            <label className="block space-y-1.5">
              <span className="text-[11px] font-mono tracking-wider text-faint">DOCUMENT TITLE</span>
              <input
                type="text"
                placeholder="e.g. Employee Handbook"
                className="w-full rounded-xl border border-line bg-glass px-3.5 py-2 text-[13.5px] text-ink outline-none focus:border-cyan/60"
                value={title}
                onChange={(e) => setTitle(e.target.value)}
                required
              />
            </label>

            <label className="block space-y-1.5">
              <span className="text-[11px] font-mono tracking-wider text-faint">DOCUMENT TYPE</span>
              <select
                className="w-full rounded-xl border border-line bg-glass px-3 py-2 text-[13.5px] text-ink outline-none focus:border-cyan/60"
                value={docType}
                onChange={(e) => setDocType(e.target.value)}
              >
                <option value="Policy">Policy</option>
                <option value="Contract">Contract</option>
                <option value="Tax_ID">Tax_ID</option>
              </select>
            </label>

            <label className="block space-y-1.5">
              <span className="text-[11px] font-mono tracking-wider text-faint">FILE INTEGRITY HASH (SHA-256)</span>
              <input
                type="text"
                placeholder="SHA-256 checksum string"
                className="w-full rounded-xl border border-line bg-glass px-3.5 py-2 text-[13.5px] text-ink outline-none focus:border-cyan/60 font-mono"
                value={fileHash}
                onChange={(e) => setFileHash(e.target.value)}
                required
              />
            </label>

            {editingDoc && (
              <>
                <label className="block space-y-1.5">
                  <span className="text-[11px] font-mono tracking-wider text-faint">STATUS</span>
                  <select
                    className="w-full rounded-xl border border-line bg-glass px-3 py-2 text-[13.5px] text-ink outline-none focus:border-cyan/60"
                    value={docStatus}
                    onChange={(e) => setDocStatus(e.target.value)}
                  >
                    <option value="Draft">Draft</option>
                    <option value="Signed">Signed</option>
                    <option value="Locked">Locked</option>
                  </select>
                </label>
                <label className="block space-y-1.5 md:col-span-2">
                  <span className="text-[11px] font-mono tracking-wider text-faint">SIGNATURE CODE</span>
                  <input
                    type="text"
                    placeholder="Signature hash metadata"
                    className="w-full rounded-xl border border-line bg-glass px-3.5 py-2 text-[13.5px] text-ink outline-none focus:border-cyan/60 font-mono"
                    value={docSignature}
                    onChange={(e) => setDocSignature(e.target.value)}
                  />
                </label>
              </>
            )}

            <div className="md:col-span-2 flex justify-end gap-3 pt-2">
              <GhostButton onClick={resetForm} className="px-4 py-2">
                Cancel
              </GhostButton>
              <AuroraButton
                type="submit"
                disabled={actioning === "form-submit"}
                className="h-10 px-5 text-[13.5px]"
              >
                {actioning === "form-submit" ? "Saving..." : "Save Document"}
              </AuroraButton>
            </div>
          </form>
        </GlassCard>
      )}

      <div className="grid lg:grid-cols-3 gap-5">
        {/* Left list pane */}
        <GlassCard className="p-5 space-y-4 lg:col-span-1">
          <div className="flex flex-wrap items-center justify-between gap-3">
            <div>
              <h3 className="font-display text-[15px] font-semibold text-ink">
                Secure Vault Explorer
              </h3>
              <p className="text-[12px] text-dim">
                Encrypted credentials and compliance items.
              </p>
            </div>
          </div>

          <div className="flex items-center gap-2">
            <input
              type="text"
              placeholder="Search Employee UUID"
              className="w-full rounded-xl border border-line bg-glass px-3.5 py-1.5 text-[12.5px] text-ink placeholder:text-faint outline-none focus:border-cyan/60"
              value={employeeId}
              onChange={(e) => setEmployeeId(e.target.value)}
            />
            <AuroraButton onClick={() => loadDocuments(employeeId)} disabled={loading} className="h-8 px-3 text-[12.0px]">
              Find
            </AuroraButton>
          </div>

          <div className="flex gap-2">
            <GhostButton onClick={openCreateForm} className="w-full py-1.5 text-[12px]">
              Add Document
            </GhostButton>
          </div>

          {loading && documents.length === 0 ? (
            <div className="text-center py-6 text-dim text-sm animate-pulse">
              Unlocking documents from secure vault...
            </div>
          ) : documents.length === 0 ? (
            <div className="text-center py-6 text-dim text-[12.5px] border border-dashed border-line rounded-xl bg-glass">
              No files found in the vault for this employee.
            </div>
          ) : (
            <div className="space-y-2 max-h-[400px] overflow-y-auto pr-1">
              {documents.map((doc) => (
                <div
                  key={doc.id.toString()}
                  onClick={() => setSelectedDoc(doc)}
                  className={`p-3 rounded-xl border cursor-pointer transition-all ${
                    selectedDoc?.id.toString() === doc.id.toString()
                      ? "border-cyan/45 bg-glasshi/30"
                      : "border-line bg-glass hover:bg-glasshi/10"
                  }`}
                >
                  <div className="font-semibold text-[13px] text-ink truncate">
                    {doc.title}
                  </div>
                  <div className="flex justify-between items-center mt-1.5">
                    <Chip tone="dim">{doc.document_type}</Chip>
                    <Chip tone={doc.status === "Signed" ? "mint" : "amber"}>
                      {doc.status}
                    </Chip>
                  </div>
                </div>
              ))}
            </div>
          )}
        </GlassCard>

        {/* Right preview/signing pane */}
        <div className="lg:col-span-2">
          {selectedDoc ? (
            <GlassCard className="p-6 space-y-5">
              <div className="flex justify-between items-start border-b border-line pb-4">
                <div>
                  <h3 className="font-display text-[16px] font-semibold text-ink">
                    {selectedDoc.title}
                  </h3>
                  <div className="text-[11.5px] text-faint font-mono mt-1">
                    Document ID: {selectedDoc.id.toString().toUpperCase()}
                  </div>
                </div>
                <div className="flex items-center gap-2">
                  <Chip tone="violet">{selectedDoc.document_type}</Chip>
                  <Chip tone={selectedDoc.status === "Signed" ? "mint" : "amber"}>
                    {selectedDoc.status}
                  </Chip>
                  <GhostButton
                    onClick={() => openEditForm(selectedDoc)}
                    disabled={actioning !== null}
                    className="px-2.5 py-1 text-[11px]"
                  >
                    Edit
                  </GhostButton>
                  <GhostButton
                    onClick={() => handleDelete(selectedDoc.id)}
                    disabled={actioning !== null}
                    className="px-2.5 py-1 text-[11px] border-rose/30 text-rose hover:bg-rose/10"
                  >
                    Delete
                  </GhostButton>
                </div>
              </div>

              {/* Document Mock Viewer */}
              <div className="rounded-xl border border-line bg-void/35 p-5 text-[13.5px] text-dim leading-relaxed font-serif min-h-[180px]">
                <div className="border-b border-line/50 pb-2.5 mb-3 font-semibold font-sans uppercase text-[11px] tracking-wider text-faint">
                  Document Integrity Content Verification
                </div>
                <p>
                  This document serves as formal confirmation of compliance protocols within the Employee Tracker HRMS ecosystem. Under the zero-trust framework, mutations affecting core profiles are cryptographically linked to the append-only ledger.
                </p>
                <p className="mt-3">
                  Document Checksum: <span className="font-mono text-[11.5px] text-cyan">{selectedDoc.file_hash}</span>
                </p>
                {selectedDoc.status === "Signed" && (
                  <div className="mt-4 border-t border-dashed border-mint/20 pt-3 flex flex-col gap-1 font-mono text-[11.5px]">
                    <div className="text-mint font-semibold">✓ Cryptographically Signed:</div>
                    <div className="text-mint select-all">{selectedDoc.signature}</div>
                    <div className="text-faint">Timestamp: {new Date(selectedDoc.signed_at || "").toLocaleString()}</div>
                  </div>
                )}
              </div>

              {/* Signing controls */}
              {selectedDoc.status === "Draft" && (
                <div className="border-t border-line pt-4 space-y-3">
                  <div className="font-display text-[14px] font-semibold text-ink">
                    Electronic Signature Required
                  </div>
                  <p className="text-[12.5px] text-dim">
                    Enter your name or employee code below to apply a legally-binding, SHA-256 backed cryptographic signature to this file.
                  </p>
                  <form onSubmit={handleSign} className="flex flex-wrap items-center gap-3">
                    <input
                      type="text"
                      placeholder="Enter Full Name to sign..."
                      className="flex-1 min-w-[200px] rounded-xl border border-line bg-glass px-3.5 py-2 text-[13.5px] text-ink outline-none focus:border-cyan/60"
                      value={signatureText}
                      onChange={(e) => setSignatureText(e.target.value)}
                      required
                      disabled={signing}
                    />
                    <AuroraButton
                      type="submit"
                      disabled={signing || !signatureText.trim()}
                      className="h-10 px-5 text-[13.5px]"
                    >
                      {signing ? "Sealing Document..." : "Seal & Sign"}
                    </AuroraButton>
                  </form>
                </div>
              )}
            </GlassCard>
          ) : (
            <GlassCard className="p-6 text-center text-dim text-sm min-h-[300px] flex items-center justify-center border border-dashed border-line">
              Select a document from the vault explorer to view details.
            </GlassCard>
          )}
        </div>
      </div>
    </div>
  );
}
