// SCR1-style optional trace ports. The first comma belongs to the branch.
module trace_top;
  trace #(
    .WIDTH(W)
`ifdef CONFIG
    ,
    .DEPTH(D),
    .MODE(FAST)
`endif
  ) u_trace (
    .rst_n(rst_n),
    .clk(clk)
`ifdef TRACE
    ,
    .hart_i(hart),

    // > Pipeline
      // > Register file
    .write_i(wr),
    .data_i(data),
      // > Execute
    .pc_i(pc),
    .valid_i(valid)
`elsif EVENTS
    , // Optional event signals
    .irq_i(irq),
    .exc_i(exc)
`endif
  );

  // An actual comma-first row after the separator still selects leading commas.
  trace u_extra (
    .clk(clk)
`ifdef EXTRA
    ,
    // > Events
    .a(a)
    ,.long_name(b)
    ,.unused()
`else
    , .test_i(test)
    ,.scan_i(scan)
`endif
  );
endmodule
