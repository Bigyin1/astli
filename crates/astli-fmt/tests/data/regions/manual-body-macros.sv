// A tab-indented macro between declarations and assignments stays in the fold.
(* astli_fmt_regions *)
module registers;
  //------- Registers
	logic data_q;
	`FF(data_q,data_d,'0)
	assign data_o=data_q;
  //___________//
  logic outside;
endmodule

// A macro can be the only item, with or without a trailing semicolon.
module checks;
  // Reset
    `ASSERT(Reset, !rst_ni |-> !valid_i);
  // Defaults
    `DEFAULT_CHECKS
endmodule

// The semicolon belongs to the call. A dedent closes only the inner fold.
interface bus_if;
  // Monitors
    // Checks
      `ASSERT(Handshake,valid_i |-> ready_i);
      `ASSERT(
        Reset,
        !rst_ni |-> !valid_i
      )
    assign active=valid_i;
  logic outside;
endinterface

// Calls in a process and in an expression keep their usual layout.
module capture;
  // Sample
	always_ff @(posedge clk_i) begin
		`CHECK(data_i);
		data_q<=`MASK(data_i);
	end
  logic outside;
endmodule

// An unindented call does not start a fold or extend a marked declaration group.
module boundaries;
  // Checks
  `CHECK(data_i)
  // > Registers
  logic data_q;
  `FF(data_q,data_d,'0)
endmodule
