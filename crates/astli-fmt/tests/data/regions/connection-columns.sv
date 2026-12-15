// Named parameters and ports choose comma placement independently.
(* astli_fmt_regions *)
module fabric;
  bridge #(
    // > Widths
    .W(8), .DEPTH(`DEPTH(N))
  ) u_bridge (
    // Clocks
       .clk_i(clk_i) // system clock
      ,.rst_ni(rst_ni)

    // AXI
      // AW
        ,.awvalid_i(valid)
        ,.awaddr_i(address)
      // W
        ,.wdata_i(data)
        ,.wstrb_i(strb)
        // Optional
          ,.byte_enable_o()
          ,.wuser_i(`PACK(a,b))
      ,.error_o(err)

    // APB
      // Control
        ,.psel_o(sel)
        ,.pen_o(en)
      // Response
        ,.q_o()
    ,.irq_o(irq)
  );

  // The reserved column of the first row is not a region indentation.
  device #(
     .DataWidth(8)
    ,.IdWidth(W)
  ) u_device (
    // Clock and reset
     .clk_i(clk_i)
    ,.rst_ni(rst_ni)
    // > AXI
      // > AW
    ,.awvalid_i(valid)
    ,.awaddr_i(address)
      // > W
    ,.wdata_i(data)
    ,.wstrb_i(strb)
    // > Interrupts
    ,.irq_o(irq)
    ,.busy
    ,.*
  );

  // Branch commas remain in their branches, even with no default branch.
  device u_debug (
     .clk_i(clk)
    ,.rst_ni(rst_n)
`ifdef HAS_DEBUG
    // Debug
      ,.dbg_o(dbg)
      ,.data_o(data)
`elsif HAS_TEST
    ,.test_o(test)
`else
    ,.unused_o()
`endif
    ,.ready_o()
  );

  // The first inter-line comma wins in each mixed list, also at an outdent.
  device u_mixed (
    .a(a)
    ,.b(b)
    // Outputs
      ,.c(c),
    .d(d)
  );
  device u_trailing (
    .a(a),
    .b(b),
    // Outputs
      .c(c)
    ,.d(d)
  );
endmodule
