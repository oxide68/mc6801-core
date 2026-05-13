; ---------------------------------------------------------------------------
; MC6801 CPU Integration Test Suite
; Copyright (c) 2026 Martin Åkesson
; Licensed under the Apache License, Version 2.0
;
; Build:
;   vasm6800_mot -m6801 -Fbin -o mc6801_test.bin mc6801_test.asm
;
; Each test subroutine is called from run_tests.  On success it returns via
; RTS.  On failure it loads B with the test number and jumps to test_fail,
; which writes B to FAIL_REG ($FF01) — the Rust harness detects this write
; and reports the failing test.  After all 28 tests pass, the code writes to
; PASS_REG ($FF00) and the harness returns HaltReason::Pass.
;
; The reset vector at $FFFE-$FFFF is zero-initialised RAM ($0000), so
; cpu.reset() jumps straight to start: without any loader assistance.
; All interrupt vectors are installed by the startup code at runtime.
;
; Memory layout
; -------------
ENTRY        equ  $0000     ; startup + jmp run_tests
TEST_FAIL    equ  $0050     ; test_fail stub
; ---------------------------------------------------------------------------
SWI_HANDLER  equ  $0060     ; swi_handler
IRQ_HANDLER  equ  $0090     ; irq_handler / nmi_handler
; ---------------------------------------------------------------------------
S_STACK      equ  $0400     ; system stack top  (S grows downward)
; ---------------------------------------------------------------------------
TEST_START   equ  $0500     ; run_tests + t01 .. t28
; ---------------------------------------------------------------------------
SCRATCH_RAM  equ  $A000     ; scratch RAM (load/store tests)
DP_SCRATCH   equ  $0020     ; direct page scratch ($0020-$002F, safe after startup)
SWI_COUNT    equ  $AFF0     ; SWI call counter  (zero-filled in flat binary)
SCRATCH      equ  $AFF3     ; single-byte temp for SWI counter compare
IRQ_CALLED   equ  $AFF4     ; set to 1 by irq_handler
NMI_CALLED   equ  $AFF6     ; set to 1 by nmi_handler
S_SAVE       equ  $AFF8     ; 2-byte save area for stack pointer
; ---------------------------------------------------------------------------
PASS_REG     equ  $FF00     ; write any value → pass
FAIL_REG     equ  $FF01     ; write test# → fail
TRIGGER_IRQ  equ  $FF02     ; write 1 to assert IRQ, 0 to deassert
TRIGGER_NMI  equ  $FF03     ; write any value → one NMI pulse
; ---------------------------------------------------------------------------
VEC_NMI      equ  $FFFC
VEC_IRQ      equ  $FFF8
VEC_SWI      equ  $FFFA
; ---------------------------------------------------------------------------


; ---------------------------------------------------------------------------
; Startup
; ---------------------------------------------------------------------------

            org  ENTRY

start:
            lds  #S_STACK

            ; Install interrupt vectors into RAM
            ldx  #swi_handler
            stx  >VEC_SWI
            ldx  #irq_handler
            stx  >VEC_IRQ
            ldx  #nmi_handler
            stx  >VEC_NMI

            ; Clear SWI call counter, scratch bytes and interrupt flags
            clr  >SWI_COUNT
            clr  >SCRATCH
            clr  >IRQ_CALLED
            clr  >NMI_CALLED

            clra

            jmp  run_tests

; ---------------------------------------------------------------------------
; test_fail: B = failing test number
; Writes B to FAIL_REG (stops the emulator), then loops forever.
; ---------------------------------------------------------------------------

            org  TEST_FAIL

test_fail:
            stab  >FAIL_REG
            bra  test_fail

; ---------------------------------------------------------------------------
; SWI interrupt handler
;
; Increments SWI_COUNT then clobbers A/B/X with distinctive values so that
; RTI can be verified to restore them.
; ---------------------------------------------------------------------------

            org  SWI_HANDLER

swi_handler:
            inc  >SWI_COUNT
            lda  #$AA
            ldb  #$BB
            ldx  #$CCDD
            rti

; ---------------------------------------------------------------------------
; IRQ / NMI interrupt handlers
;
; irq_handler: clobbers A/B/X to verify RTI restores them; deasserts IRQ.
; nmi_handler: clobbers A/B/X to verify RTI restores them.
; ---------------------------------------------------------------------------

            org  IRQ_HANDLER

irq_handler:
            inc  >IRQ_CALLED
            lda  #$AA
            ldb  #$BB
            ldx  #$CCDD
            clr  >TRIGGER_IRQ         ; deassert IRQ before RTI
            rti

nmi_handler:
            inc  >NMI_CALLED
            lda  #$AA
            ldb  #$BB
            ldx  #$CCDD
            rti

; ---------------------------------------------------------------------------
; run_tests: call every test subroutine, then signal PASS
; ---------------------------------------------------------------------------

            org  TEST_START

run_tests:
            jsr  t01_imm_loads
            jsr  t02_ext_stores
            jsr  t03_direct
            jsr  t04_indexed
            jsr  t05_alu_add
            jsr  t06_add_flags
            jsr  t07_alu_sub
            jsr  t08_sub_flags
            jsr  t09_logic
            jsr  t10_unary
            jsr  t11_shifts
            jsr  t12_mul_abx
            jsr  t13_cmp
            jsr  t14_tap_tpa
            jsr  t15_stack_s
            jsr  t16_asld_lsrd
            jsr  t17_tfr
            jsr  t18_bit
            jsr  t19_branches
            jsr  t20_aba_sba
            jsr  t21_jsr_rts_bsr
            jsr  t22_swi
            jsr  t23_cba
            jsr  t24_lds_sts
            jsr  t25_daa
            jsr  t26_irq
            jsr  t27_mem_shifts
            jsr  t28_nmi

            ldb  #28
            stab  >PASS_REG
            bra  run_tests

; ---------------------------------------------------------------------------
; t01 — Immediate loads: LDA LDB LDD LDX  +  Z/N flags
; ---------------------------------------------------------------------------

t01_imm_loads:
            lda  #$42
            cmpa #$42
            bne  t01_fail

            ; LDA #0 sets Z
            lda  #$00
            bne  t01_fail

            ; LDA #$80 sets N
            lda  #$80
            bpl  t01_fail

            ldb  #$55
            cmpb #$55
            bne  t01_fail

            ldd  #$8055
            subd #$8055
            bne  t01_fail
            ldd  #$1234
            subd #$1234
            bne  t01_fail

            ldx  #$ABCD
            cmpx #$ABCD
            bne  t01_fail

            rts

t01_fail:
            ldb  #1
            jmp  test_fail

; ---------------------------------------------------------------------------
; t02 — Extended addressing: STx / LDx store-then-reload roundtrip
; ---------------------------------------------------------------------------

t02_ext_stores:
            ldaa #$A5
            staa >SCRATCH_RAM
            clra
            ldaa >SCRATCH_RAM
            cmpa #$A5
            bne  t02_fail

            ldab #$5A
            stab >SCRATCH_RAM+1
            clrb
            ldab >SCRATCH_RAM+1
            cmpb #$5A
            bne  t02_fail

            ldd  #$1234
            std  >SCRATCH_RAM+2
            ldd  #$0000
            ldd  >SCRATCH_RAM+2
            subd #$1234
            bne  t02_fail

            ldx  #$5678
            stx  >SCRATCH_RAM+4
            ldx  #$0000
            ldx  >SCRATCH_RAM+4
            cmpx #$5678
            bne  t02_fail

            rts

t02_fail:
            ldb  #2
            jmp  test_fail

; ---------------------------------------------------------------------------
; t03 — Direct page addressing  (DP = $00, page at $0000-$00FF)
; ---------------------------------------------------------------------------

t03_direct:
            lda  #$77
            staa <DP_SCRATCH
            clra
            ldaa <DP_SCRATCH
            cmpa #$77
            bne  t03_fail

            ldab #$88
            stab <DP_SCRATCH+1
            clrb
            ldab <DP_SCRATCH+1
            cmpb #$88
            bne  t03_fail

            ldx  #$ABCD
            stx  <DP_SCRATCH+2
            ldx  #$0000
            ldx  <DP_SCRATCH+2
            cmpx #$ABCD
            bne  t03_fail

            rts

t03_fail:
            ldb  #3
            jmp  test_fail

; ---------------------------------------------------------------------------
; t04 — Indexed addressing modes
; ---------------------------------------------------------------------------

t04_indexed:
            lda  #$12
            staa >SCRATCH_RAM+16
            ldaa #$34
            staa >SCRATCH_RAM+17

            ; 0,X  zero-offset indexed
            ldx  #SCRATCH_RAM+16
            ldaa 0,x
            cmpa #$12
            bne  t04_fail

            ; 1,X  constant offset
            ldaa 1,x
            cmpa #$34
            bne  t04_fail

            rts

t04_fail:
            ldb  #4
            jmp  test_fail

; ---------------------------------------------------------------------------
; t05 — ALU ADD: ADDA ADDB ADDD ADCA ADCB
; ---------------------------------------------------------------------------

t05_alu_add:
            lda  #$10
            adda #$05
            cmpa #$15
            bne  t05_fail

            ldb  #$20
            addb #$30
            cmpb #$50
            bne  t05_fail

            ldd  #$1000
            addd #$0234
            subd #$1234
            bne  t05_fail

            ; ADCA: produce carry via $FF+$01, then add with that carry
            ldaa #$FF
            adda #$01              ; result $00, C=1
            ldaa #$00
            adca #$00              ; $00 + $00 + C(1) = $01
            cmpa #$01
            bne  t05_fail

            ; ADCB: same pattern
            ldab #$FF
            addb #$01              ; result $00, C=1
            ldab #$01
            adcb #$01              ; $01 + $01 + C(1) = $03
            cmpb #$03
            bne  t05_fail

            rts

t05_fail:
            ldb  #5
            jmp  test_fail

; ---------------------------------------------------------------------------
; t06 — ADD flags: Z N C V from ADDA
; ---------------------------------------------------------------------------

t06_add_flags:
            ; Z and C: $FE + $02 = $00, Z=1 C=1
            ldaa #$FE
            adda #$02
            bne  t06_fail         ; Z should be set
            bcc  t06_fail         ; C should be set

            ; N and V: $70 + $70 = $E0, N=1 V=1 (positive + positive = negative)
            ldaa #$70
            adda #$70
            bpl  t06_fail         ; N should be set
            bvc  t06_fail         ; V should be set

            ; C set: $FF + $01
            ldaa #$FF
            adda #$01
            bcc  t06_fail         ; C should be set

            ; C clear: $40 + $3F = $7F
            ldaa #$40
            adda #$3F
            bcs  t06_fail         ; C should be clear

            rts

t06_fail:
            ldb  #6
            jmp  test_fail

; ---------------------------------------------------------------------------
; t07 — ALU SUB: SUBA SUBB SUBD SBCA SBCB
; ---------------------------------------------------------------------------

t07_alu_sub:
            lda  #$50
            suba #$10
            cmpa #$40
            bne  t07_fail

            ldb  #$FF
            subb #$0F
            cmpb #$F0
            bne  t07_fail

            ldd  #$1000
            subd #$0100
            subd #$0F00
            bne  t07_fail

            ; SBCA: cause borrow, then subtract with that borrow
            ldaa #$10
            suba #$20              ; $10 - $20 → borrow, C=1
            ldaa #$05
            sbca #$02              ; $05 - $02 - C(1) = $02
            cmpa #$02
            bne  t07_fail

            ; SBCB
            ldab #$05
            subb #$10              ; borrow, C=1
            ldab #$20
            sbcb #$05              ; $20 - $05 - C(1) = $1A
            cmpb #$1A
            bne  t07_fail

            rts

t07_fail:
            ldb  #7
            jmp  test_fail

; ---------------------------------------------------------------------------
; t08 — SUB flags: Z N C V from SUBA
; ---------------------------------------------------------------------------

t08_sub_flags:
            ; Z: $10 - $10 = $00
            ldaa #$10
            suba #$10
            bne  t08_fail         ; Z should be set

            ; N and C (borrow): $05 - $10 = $F5
            ldaa #$05
            suba #$10
            bpl  t08_fail         ; N should be set
            bcc  t08_fail         ; C (borrow) should be set

            ; V: $80 - $01 = $7F  (–128 – 1 overflows to +127)
            ldaa #$80
            suba #$01
            bmi  t08_fail         ; N should be clear (result $7F > 0)
            bvc  t08_fail         ; V should be set

            rts

t08_fail:
            ldb  #8
            jmp  test_fail

; ---------------------------------------------------------------------------
; t09 — Logic: ANDA ANDB ORAA ORAB EORA EORB
; ---------------------------------------------------------------------------

t09_logic:
            lda  #$FF
            anda #$0F
            cmpa #$0F
            bne  t09_fail

            ; AND to zero sets Z
            lda  #$A5
            anda #$5A
            bne  t09_fail         ; $A5 & $5A = $00

            ldb  #$F0
            andb #$3C
            cmpb #$30
            bne  t09_fail

            lda  #$0F
            oraa #$F0
            cmpa #$FF
            bne  t09_fail

            ldb  #$55
            orab #$AA
            cmpb #$FF
            bne  t09_fail

            lda  #$FF
            eora #$55
            cmpa #$AA
            bne  t09_fail

            ; EOR to zero sets Z
            ldb  #$C3
            eorb #$C3
            bne  t09_fail         ; $C3 ^ $C3 = $00

            ; OR sets N flag
            lda  #$00
            oraa #$80
            bpl  t09_fail         ; N should be set

            rts

t09_fail:
            ldb  #9
            jmp  test_fail

; ---------------------------------------------------------------------------
; t10 — Unary: CLRA CLRB CLR COMA COMB NEGA NEGB INCA INCB DECA DECB TSTA
; ---------------------------------------------------------------------------

t10_unary:
            lda  #$FF
            clra
            bne  t10_fail         ; Z should be set

            ldb  #$AA
            clrb
            bne  t10_fail

            lda  #$55
            staa >SCRATCH_RAM
            clr  >SCRATCH_RAM
            ldaa >SCRATCH_RAM
            bne  t10_fail

            ldaa #$55
            coma
            cmpa #$AA
            bne  t10_fail

            ldab #$F0
            comb
            cmpb #$0F
            bne  t10_fail

            ldaa #$01
            nega
            cmpa #$FF
            bne  t10_fail

            ; NEG $80 = $80 (two's-complement wraps, V=1)
            ldab #$80
            negb
            cmpb #$80
            bne  t10_fail

            ldaa #$42
            inca
            cmpa #$43
            bne  t10_fail

            ; INC $FF → $00, Z set
            ldab #$FF
            incb
            bne  t10_fail

            ; DEC $01 → $00, Z set
            ldaa #$01
            deca
            bne  t10_fail

            ; DEC $00 → $FF, N set
            ldab #$00
            decb
            bpl  t10_fail         ; N should be set

            ; TSTA: sets N for $80, does not change A
            ldaa #$80
            tsta
            bpl  t10_fail         ; N should be set

            ldaa #$10
            staa >SCRATCH_RAM+1
            inc  >SCRATCH_RAM+1
            ldaa >SCRATCH_RAM+1
            cmpa #$11
            bne  t10_fail

            ldaa #$05
            staa >SCRATCH_RAM+2
            dec  >SCRATCH_RAM+2
            ldaa >SCRATCH_RAM+2
            cmpa #$04
            bne  t10_fail

            rts

t10_fail:
            ldb  #10
            jmp  test_fail

; ---------------------------------------------------------------------------
; t11 — Shifts: ASLA ASRA LSRA LSRB ROLA ROLB RORA RORB
; ---------------------------------------------------------------------------

t11_shifts:
            lda  #$41
            asla
            cmpa #$82
            bne  t11_fail

            ; ASLA shifts bit 7 into C
            lda  #$81
            asla
            bcc  t11_fail         ; C should be set
            cmpa #$02
            bne  t11_fail

            ; LSRA
            lda  #$80
            lsra
            cmpa #$40
            bne  t11_fail

            ; LSRA shifts bit 0 into C
            lda  #$01
            lsra
            bne  t11_fail         ; result $00, Z set
            bcc  t11_fail         ; C should be set

            ; ASRA sign-extends
            lda  #$80
            asra
            cmpa #$C0
            bne  t11_fail

            lda  #$42
            asra
            cmpa #$21
            bne  t11_fail

            ldb  #$FE
            lsrb
            cmpb #$7F
            bne  t11_fail

            ; ROLA: rotate left through C (explicit CLC/SEC to control carry state)
            clc
            ldaa #$40
            rola
            bcs  t11_fail         ; C should be clear (bit 7 of $40 was 0)
            cmpa #$80
            bne  t11_fail

            sec                   ; set C=1 for next rotate
            ldaa #$00
            rola
            cmpa #$01             ; $00 ROL with C=1 → $01
            bne  t11_fail

            ; ROLB: bit 7 shifts into C
            clc
            ldab #$80
            rolb
            bcc  t11_fail         ; C should be set (bit 7 was 1)
            cmpb #$00
            bne  t11_fail

            ; RORA: rotate right through C
            clc
            ldaa #$01
            rora
            bne  t11_fail         ; $01 ROR C=0 → $00, Z set
            bcc  t11_fail         ; C should be set (bit 0 was 1)

            ; C=1 here (shifted from bit 0 of $01); use it for next rotate
            ldaa #$00
            rora
            cmpa #$80             ; $00 ROR C=1 → $80
            bne  t11_fail

            ; RORB
            clc
            ldab #$02
            rorb
            cmpb #$01
            bne  t11_fail

            rts

t11_fail:
            ldb  #11
            jmp  test_fail

; ---------------------------------------------------------------------------
; t12 — MUL + ABX
; ---------------------------------------------------------------------------

t12_mul_abx:
            ldaa #$0C
            ldab #$0A
            mul
            subd #$0078            ; 12 × 10 = 120 = $78
            bne  t12_fail

            ldaa #$FF
            ldab #$02
            mul
            subd #$01FE            ; 255 × 2 = 510 = $01FE
            bne  t12_fail

            ; MUL by zero → D=0
            ldaa #$FF
            ldab #$00
            mul
            bne  t12_fail         ; D should be $0000

            ; ABX: X = X + B (unsigned)
            ldx  #$1000
            ldab #$10
            abx
            cmpx #$1010
            bne  t12_fail

            rts

t12_fail:
            ldb  #12
            jmp  test_fail

; ---------------------------------------------------------------------------
; t13 — CMP: CMPA CMPB CMPX  (SUBD used as 16-bit compare)
; ---------------------------------------------------------------------------

t13_cmp:
            lda  #$42
            cmpa #$42
            bne  t13_fail

            ; CMPA less (unsigned) → C set
            lda  #$01
            cmpa #$02
            bcc  t13_fail

            ; CMPA greater → C clear
            lda  #$10
            cmpa #$05
            bcs  t13_fail

            ldb  #$80
            cmpb #$80
            bne  t13_fail

            ldd  #$1234
            subd #$1234
            bne  t13_fail

            ldx  #$ABCD
            cmpx #$ABCD
            bne  t13_fail

            rts

t13_fail:
            ldb  #13
            jmp  test_fail

; ---------------------------------------------------------------------------
; t14 — TAP / TPA: transfer between accumulator A and condition code register
; ---------------------------------------------------------------------------

t14_tap_tpa:
            ; TPA: read CCR into A, verify C bit is visible
            sec
            tpa
            bita #$01             ; test C bit (bit 0)
            beq  t14_fail         ; C should be 1

            clc
            tpa
            bita #$01
            bne  t14_fail         ; C should be 0

            ; TAP: write $01 to CCR → C=1, verify BCS taken
            ldaa #$01
            tap
            bcs  t14_tap_ok
            bra  t14_fail
t14_tap_ok:
            ; TAP: write $FE to CCR → C=0, I=1 (interrupts masked)
            ldaa #$FE
            tap
            bcc  t14_cc_ok
            bra  t14_fail
t14_cc_ok:
            sei                   ; ensure interrupt mask is restored
            rts

t14_fail:
            sei
            ldb  #14
            jmp  test_fail

; ---------------------------------------------------------------------------
; t15 — PSHA/PULA  PSHB/PULB  PSHX/PULX
; ---------------------------------------------------------------------------

t15_stack_s:
            lda  #$12
            psha
            clra
            pula
            cmpa #$12
            bne  t15_fail

            ldb  #$34
            pshb
            clrb
            pulb
            cmpb #$34
            bne  t15_fail

            ldx  #$5678
            pshx
            ldx  #$0000
            pulx
            cmpx #$5678
            bne  t15_fail

            rts

t15_fail:
            ldb  #15
            jmp  test_fail

; ---------------------------------------------------------------------------
; t16 — ASLD / LSRD  (6801-specific D-register shifts)
; ---------------------------------------------------------------------------

t16_asld_lsrd:
            ; ASLD: D = D << 1 (arithmetic/logical shift left double)
            ldd  #$1234
            asld
            subd #$2468
            bne  t16_fail

            ; ASLD shifts bit 15 into C
            ldd  #$8001
            asld                  ; C=1, D=$0002
            bcc  t16_fail
            subd #$0002
            bne  t16_fail

            ; LSRD: D = D >> 1 (logical shift right double, 0 into bit 15)
            ldd  #$8000
            lsrd
            subd #$4000
            bne  t16_fail

            ; LSRD shifts bit 0 into C
            ldd  #$0001
            lsrd                  ; C=1, D=$0000
            bcc  t16_fail
            bne  t16_fail         ; D should be $0000

            rts

t16_fail:
            ldb  #16
            jmp  test_fail

; ---------------------------------------------------------------------------
; t17 — TAB / TBA / TXS / TSX
; ---------------------------------------------------------------------------

t17_tfr:
            lda  #$42
            tab
            cmpb #$42
            bne  t17_fail

            ldb  #$55
            tba
            cmpa #$55
            bne  t17_fail

            ; TXS/TSX roundtrip: TXS sets S = X-1, TSX sets X = S+1
            sts  >S_SAVE          ; save current stack pointer
            ldx  #$1234
            txs                   ; S = $1233
            ldx  #$0000
            tsx                   ; X = S+1 = $1234
            cmpx #$1234
            bne  t17_fail
            lds  >S_SAVE          ; restore stack pointer

            rts

t17_fail:
            ldb  #17
            jmp  test_fail

; ---------------------------------------------------------------------------
; t18 — BITA / BITB: bit test (AND, sets flags, does not change A or B)
; ---------------------------------------------------------------------------

t18_bit:
            ; BITA: $F0 & $F0 = $F0, N=1, Z=0
            ldaa #$F0
            bita #$F0
            bpl  t18_fail         ; N should be set
            beq  t18_fail         ; Z should be clear

            ; BITA: $F0 & $0F = $00, Z=1; A must remain $F0
            bita #$0F
            bne  t18_fail         ; Z should be set
            cmpa #$F0
            bne  t18_fail         ; A must be unchanged

            ; BITB: $AA & $55 = $00, Z=1
            ldab #$AA
            bitb #$55
            bne  t18_fail

            ; BITB: $AA & $AA, N=1
            bitb #$AA
            bpl  t18_fail         ; N should be set

            rts

t18_fail:
            ldb  #18
            jmp  test_fail

; ---------------------------------------------------------------------------
; t19 — Short conditional branches
; ---------------------------------------------------------------------------

t19_branches:
            ; BEQ
            lda  #$00              ; Z=1
            beq  t19_beq_ok
            bra  t19_fail
t19_beq_ok:
            lda  #$01              ; Z=0
            beq  t19_fail         ; must NOT branch

            ; BNE
            lda  #$01              ; Z=0
            bne  t19_bne_ok
            bra  t19_fail
t19_bne_ok:
            lda  #$00              ; Z=1
            bne  t19_fail         ; must NOT branch

            ; BCS / BCC — use SEC/CLC to control carry directly
            sec
            bcs  t19_bcs_ok
            bra  t19_fail
t19_bcs_ok:
            clc
            bcc  t19_bcc_ok
            bra  t19_fail
t19_bcc_ok:
            sec
            bcc  t19_fail         ; must NOT branch (C=1)
            clc
            bcs  t19_fail         ; must NOT branch (C=0)

            ; BMI / BPL
            ldaa #$80              ; N=1
            bmi  t19_bmi_ok
            bra  t19_fail
t19_bmi_ok:
            ldaa #$7F              ; N=0
            bpl  t19_bpl_ok
            bra  t19_fail
t19_bpl_ok:

            ; BVS / BVC — use arithmetic to set/clear V
            ldaa #$70
            adda #$70              ; $70+$70=$E0, V=1 (positive+positive=negative)
            bvs  t19_bvs_ok
            bra  t19_fail
t19_bvs_ok:
            ldaa #$40
            adda #$3F              ; $40+$3F=$7F, V=0
            bvc  t19_bvc_ok
            bra  t19_fail
t19_bvc_ok:
            rts

t19_fail:
            ldb  #19
            jmp  test_fail

; ---------------------------------------------------------------------------
; t20 — ABA / SBA: accumulator arithmetic
; ---------------------------------------------------------------------------

t20_aba_sba:
            ; ABA: A = A + B
            ldaa #$10
            ldab #$20
            aba
            cmpa #$30
            bne  t20_fail

            ; ABA overflow: $FF + $01 = $00, C=1, Z=1
            ldaa #$FF
            ldab #$01
            aba
            bne  t20_fail         ; Z should be set
            bcc  t20_fail         ; C should be set

            ; SBA: A = A - B
            ldaa #$40
            ldab #$10
            sba
            cmpa #$30
            bne  t20_fail

            ; SBA borrow: $05 - $10, C=1
            ldaa #$05
            ldab #$10
            sba
            bcc  t20_fail         ; C (borrow) should be set

            rts

t20_fail:
            ldb  #20
            jmp  test_fail

; ---------------------------------------------------------------------------
; t21 — JSR / RTS / BSR
; ---------------------------------------------------------------------------

t21_jsr_rts_bsr:
            clra
            jsr  t21_sub
            cmpa #$42
            bne  t21_fail

            clra
            bsr  t21_sub
            cmpa #$42
            bne  t21_fail

            clra
            bsr  t21_sub
            cmpa #$42
            bne  t21_fail

            rts

t21_sub:
            lda  #$42
            rts

t21_fail:
            ldb  #21
            jmp  test_fail

; ---------------------------------------------------------------------------
; t22 — SWI: RTI must restore A B X; call counter must increment
; ---------------------------------------------------------------------------

t22_swi:
            ; Compute expected counter value (current + 1)
            lda  >SWI_COUNT
            inca
            staa >SCRATCH

            ; Load known values then call SWI
            ldaa #$01
            ldab #$02
            ldx  #$0304
            swi

            ; RTI should have restored all three registers
            cmpa #$01
            bne  t22_fail
            cmpb #$02
            bne  t22_fail
            cmpx #$0304
            bne  t22_fail

            ; Verify counter incremented
            ldaa >SWI_COUNT
            cmpa >SCRATCH
            bne  t22_fail

            rts

t22_fail:
            ldb  #22
            jmp  test_fail

; ---------------------------------------------------------------------------
; t23 — CBA: compare B with A, flags set as A - B (neither register changed)
; ---------------------------------------------------------------------------

t23_cba:
            ; A == B → Z=1
            ldaa #$42
            ldab #$42
            cba
            bne  t23_fail

            ; A > B (unsigned) → C=0
            ldaa #$50
            ldab #$40
            cba
            bcs  t23_fail

            ; A < B (unsigned) → C=1 (borrow)
            ldaa #$10
            ldab #$20
            cba
            bcc  t23_fail

            ; signed overflow: $80 - $01 → V=1
            ldaa #$80
            ldab #$01
            cba
            bvc  t23_fail         ; V should be set

            rts

t23_fail:
            ldb  #23
            jmp  test_fail

; ---------------------------------------------------------------------------
; t24 — LDS / STS: load and store the stack pointer
; ---------------------------------------------------------------------------

t24_lds_sts:
            sts  >S_SAVE          ; save current stack pointer

            ; LDS immediate, then verify via TSX (X = S+1)
            lds  #$0380
            tsx                   ; X = S+1 = $0381
            cmpx #$0381
            bne  t24_fail

            ; STS: store S, reload via LDX and compare
            sts  >SCRATCH_RAM
            ldx  >SCRATCH_RAM
            cmpx #$0380
            bne  t24_fail

            lds  >S_SAVE          ; restore stack pointer
            rts

t24_fail:
            ldb  #24
            jmp  test_fail

; ---------------------------------------------------------------------------
; t25 — DAA: decimal-adjust after BCD addition
; ---------------------------------------------------------------------------

t25_daa:
            ; $18 + $19 = $31 binary; H=1 (half carry); DAA → $37
            clc
            lda  #$18
            adda #$19
            daa
            cmpa #$37
            bne  t25_fail

            ; $39 + $01 = $3A binary; lower nibble $A > 9; DAA → $40
            clc
            lda  #$39
            adda #$01
            daa
            cmpa #$40
            bne  t25_fail

            ; $99 + $01 = $9A; DAA → $00 with carry out
            clc
            lda  #$99
            adda #$01
            daa
            bne  t25_fail         ; result should be $00
            bcc  t25_fail         ; carry should be set

            rts

t25_fail:
            ldb  #25
            jmp  test_fail

; ---------------------------------------------------------------------------
; t26 — IRQ: level-triggered, full register frame, RTI restores all regs
;
; Flow:
;   1. Pre-load B/X with known sentinel values.
;   2. Enable IRQ by clearing the I bit (CLI).
;   3. Write 1 to TRIGGER_IRQ — the harness asserts cpu.set_irq(true) before
;      the very next cpu.step(), so the CPU takes the interrupt before NOP.
;   4. irq_handler increments IRQ_CALLED, clobbers A/B/X, deasserts IRQ,
;      then RTIs — restoring the full frame including B/X.
;   5. Verify IRQ_CALLED == 1 and B/X == original sentinels.
; ---------------------------------------------------------------------------

t26_irq:
            clr  >IRQ_CALLED

            ; Pre-load sentinels in registers that the handler will clobber
            ldb  #$55
            ldx  #$1234

            cli                    ; enable IRQ (clear I bit)
            ldaa #$01
            staa >TRIGGER_IRQ      ; assert IRQ; CPU takes it before the next step

            nop                    ; execution resumes here after RTI

            ; handler incremented IRQ_CALLED
            ldaa >IRQ_CALLED
            cmpa #$01
            bne  t26_fail

            ; RTI must have restored B and X (handler clobbered them)
            cmpb #$55
            bne  t26_fail
            cmpx #$1234
            bne  t26_fail

            sei                    ; re-mask IRQ
            rts

t26_fail:
            sei
            ldab #26
            jmp  test_fail

; ---------------------------------------------------------------------------
; t27 — Memory shifts: ASL LSR ROL ROR on extended-address memory locations
; ---------------------------------------------------------------------------

t27_mem_shifts:
            ; ASL: $01 << 1 = $02, C=0
            ldaa #$01
            staa >SCRATCH_RAM
            asl  >SCRATCH_RAM
            ldaa >SCRATCH_RAM
            cmpa #$02
            bne  t27_fail

            ; ASL shifts bit 7 into C: $81 << 1 = $02, C=1
            ldaa #$81
            staa >SCRATCH_RAM
            asl  >SCRATCH_RAM
            bcc  t27_fail         ; C should be set
            ldaa >SCRATCH_RAM
            cmpa #$02
            bne  t27_fail

            ; LSR: $80 >> 1 = $40 (logical, C=0)
            ldaa #$80
            staa >SCRATCH_RAM
            lsr  >SCRATCH_RAM
            ldaa >SCRATCH_RAM
            cmpa #$40
            bne  t27_fail

            ; ROL with C=1: $40 ROL → $81
            sec
            ldaa #$40
            staa >SCRATCH_RAM
            rol  >SCRATCH_RAM
            ldaa >SCRATCH_RAM
            cmpa #$81
            bne  t27_fail

            ; ROR with C=0: $01 ROR → $00, C=1
            clc
            ldaa #$01
            staa >SCRATCH_RAM
            ror  >SCRATCH_RAM
            bcc  t27_fail         ; C should be set (old bit 0 was 1)
            ldaa >SCRATCH_RAM
            bne  t27_fail         ; result should be $00

            rts

t27_fail:
            ldb  #27
            jmp  test_fail

; ---------------------------------------------------------------------------
; t28 — NMI: edge-triggered, non-maskable, full register frame
;
; SEI is set before firing the NMI to demonstrate that the Non-Maskable
; Interrupt fires regardless of the I bit.
; Writing to TRIGGER_NMI delivers a one-shot NMI pulse via cpu.trigger_nmi().
; nmi_handler clobbers A/B/X; RTI must restore the original sentinels.
; ---------------------------------------------------------------------------

t28_nmi:
            clr  >NMI_CALLED

            ; Pre-load sentinels that the handler will clobber
            ldab #$77
            ldx  #$AABB

            ; Mask IRQ (I=1) — NMI must still fire
            sei

            ldaa #$01
            staa >TRIGGER_NMI      ; fire NMI pulse; CPU takes it before the next step

            nop                    ; execution resumes here after RTI

            ; handler incremented NMI_CALLED
            ldaa >NMI_CALLED
            cmpa #$01
            bne  t28_fail

            ; RTI must have restored B and X (handler clobbered them)
            cmpb #$77
            bne  t28_fail
            cmpx #$AABB
            bne  t28_fail

            rts

t28_fail:
            ldab #28
            jmp  test_fail
