-- 唐门接引弟子 模板 唐门侍卫
-- By: Dan_Deng(2003-10-28) 由人物对话修改而来
-- Update: Dan_Deng(2004-05-25) 体服技能全开修改（调用外部文件方式）
Include("\\script\\task\\newtask\\newtask_head.lua")
Include("\\script\\task\\newtask\\education\\knowmagic.lua")
Include("\\script\\global\\skills_table.lua")
Include("\\script\\global\\map_helper.lua")
Include( "\\script\\missions\\freshman_match\\head.lua" )
npc_name = "Đường Môn Thị vệ "

function default_talk()
	player_Faction = GetFaction()
	Uworld1000 = nt_getTask(1000)
	if (( Uworld1000 == 240 ) or ( Uworld1000 == 250 )) and ( GetLastFactionNumber() == 2 ) then
			nt_setTask(1000,250)
			Talk(1,"Uworld1000_jiaoyutangmen","Ngươi đã là đệ tử của bổn phái, không cần đi nữa, có thể trực tiếp gặp Long Ngũ nói chuyện.")
	elseif (player_Faction == "tangmen") then
		Say("Môn chủ phái ngươi đến đây làm gì??",4,"Xin đưa tại hạ về Tổng đàn!/return_yes","Tìm hiểu khu vực luyện công/map_help","Tìm hiểu võ nghệ bổn môn/skill_help","Ta phải đi làm việc khác đây/no")
--		Say("唐门侍卫：不好意思，因为有些人的任务状态不正确，我们正在重新为门下弟子进行检查。你要检查你的任务状态吗？如果你认为你的状态是正确的就不必检查了。",2,"检查/tm_check_yes","不用了/tm_check_no")
	elseif (player_Faction == "emei") then				
		Talk(1,"","Quý phái đối và bổn môn trước tới nay chưa hề qua lại! Không biết có gì chỉ giáo!")
	elseif (player_Faction == "cuiyan") then
		Talk(1,"","Bổn môn hành sự tuy không theo luật lệ, nhưng cũng không bao giờ bắt nạt những phụ nữ yếu đuối!")
	elseif (player_Faction == "wudu") then
		Talk(1,"","Độc dược của Ngũ độc giáo tuy lợi hại nhưng cũng chưa chắc đã thắng được ám khí của Đường môn! Lúc nào rảnh rỗi ta xin thỉnh giáo vài chiêu!")
	elseif (player_Faction == "tianwang") then
		Talk(1,"","Quý bang xa tận Động Đình Hồ, trước giờ hình như chưa qua lại với bổn bang! Xin hỏi có gì chỉ giáo?!")
	elseif (player_Faction == "shaolin") then
		Talk(1,"","Bổn môn xưa nay vốn chẳng ưa gì cái bọn tự xưng là danh môn chính phái các ngươi")
	elseif (player_Faction == "wudang") then
		Talk(1,"","Bổn môn xưa nay vốn chẳng ưa gì cái bọn tự xưng là danh môn chính phái các ngươi")
	elseif (player_Faction == "kunlun") then
		Talk(1,"","Có gì chỉ giáo?")
	elseif (player_Faction == "tianren") then
		Talk(1,"","Ta ngươi vốn không địch thù, cũng chưa kết qua bằng hữu! Không biết phải đối đãi thế nào cho tiện đây!")
	elseif (player_Faction == "gaibang") then
		Talk(1,"","Không ngờ cái bọn ăn mày đó mà cũng có thể vang danh thiên hạ! Tại hạ thật muôn phần bái phục")
	elseif (nt_getTask(75) == 255) then		-- 学了野球拳的，不允许再入门派
		Talk(1,"","Tự học khổ luyện! Tiền đồ rất sáng lạn! Tại hạ vô cùng bội phục!")
	else
		UTask_tm = nt_getTask(2)
		if ((UTask_tm > 5*256) and (UTask_tm < 10*256)) then		-- 入门任务中
			Talk(1,"","Ngươi đã tiếp nhận nhiệm vụ nhập môn ở Trúc Hải Tam Quan đến giờ vẫn chưa hoàn thành. Hãy mau đi lấy 3 cây gậy trúc Xanh, Tím, Trắng mang đến giao cho đồng môn ở lối ra!")
		elseif (UTask_tm >= 70) and (GetFaction() ~= "tangmen") then					--已经出师
			Say("Lâu quá không gặp! Sau khi xuất sư đã lập nên kỳ tích gì chưa? Kể nghe thử!",3,"Tìm hiểu sở trường luyện công/map_help","Tìm hiểu võ nghệ bổn môn/skill_help","Kết thúc đối thoại/no")
		else
			Talk(2, "select", "Đường môn hùng cứ Xuyên Thục, ám khí và hỏa khí đã lừng danh thiên hạ. Người trong giang hồ nghe đến Đường môn thảy đều biến sắc, đủ thấy sự lợi hại của bổn môn", "Cái gì là Võ lâm chính đạo, dân tộc đại nghĩa? Toàn là bọn láo toét. Bổn môn không ưa bọn chính đạo, cũng chẳng kết giao với tà đạo. Muốn gia nhập bổn môn không phải là chuyện đơn giản!")
		end
	end
end;

function select()
	UTask_tm = nt_getTask(2)
	UTask_wu = nt_getTask(10)
	if ((UTask_wu > 5*256) and (UTask_wu < 10*256)) then		-- 已接了五毒入门任务
		Talk(1,"","Tài hoa tuấn kiệt như ngươi, lại đi gia nhâp Ngũ Độc giáo.Chậc! Đáng tiếc! Đáng tiếc!")
	elseif (GetSeries() == 1) and (GetCamp() == 0) and (UTask_wu < 5*256) and (UTask_tm < 5*256) then		--木系、未入五毒唐门
		if (GetLevel() >= 10) then						--等级达到十级
			Say("Bổn môn ám khí đã lừng danh thiên hạ. Cạm bẫy thuật cũng khiến võ lâm nhiều phen khiếp vía. Ngươi có muốn tìm hiểu một vài sở trường không?", 3, "Gia nhập Đường Môn/go", "Để ta suy nghĩ kỹ lại xem/no","Tìm hiểu tinh hoa võ nghệ các môn phái/Uworld1000_knowmagic")
		else
			Talk(1,"","Căn bản của ngươi còn kém lắm! Hãy đi luyện tập thêm, bao giờ đến <color=Red>cấp 10<color> lại đến tìm ta!")
		end
	end
end;

function go()
	Uworld1000 = nt_getTask(1000)
	if ( Uworld1000 == 240 ) or ( Uworld1000 == 250 ) then
		nt_setTask(1000,260)
	end
	SetRevPos(25,15)	 				--设置重生点
	nt_setTask(2, 10*256)
	SetFaction("tangmen")      				--玩家加入唐门
	SetCamp(3)
	SetCurCamp(3)
	SetRank(25)
	nt_setTask(137,62)
	SetLastFactionNumber(2)
-- 直接处理流程
--	nt_setTask(2,80*256)
--	SetRank(76)
--	Msg2Player("欢迎你加入唐门，测试中直接学会本门所有技能。")
	add_tm(GetLevel())			-- 调用skills_table.lua中的函数，参数为学到多少级技能。
-- 结束
	Msg2Player("Hoan nghênh bạn gia nhập Đường mô, trở thành Tạp dịch! Học được võ công Tích Lịch Đơn")
	AddNote("Gia nhập Đường Môn, trở thành Tạp dịch.")
	Msg2Faction("tangmen",GetName().."từ hôm nay gia nhập Đường Môn, xin bái kiến các vị huynh tỷ. Mong các vị quan tâm chỉ giáo!",GetName())
---off--	NewWorld(25, 3982, 5235)				--把玩家传送到门派入口

end;

function return_yes()
	NewWorld(25, 3982, 5235)			--把玩家传送到门派入口
end;

function tm_check_yes()
	if (GetSeries() ~= 1) then
		Talk(1,"","Ngươi không thuộc nhóm Ngũ hành của ta, đến đây làm gì? Hãy lên diễn đàn học hỏi thêm đi")
	elseif (HaveMagic(58) >= 0) then		-- 做完了50级任务,天罗地网
		nt_setTask(2,60*256)
		Talk(1,"","Ta đã phục hồi lại trạng thái nhiệm vụ của ngươi! Bây giờ ngươi có thể đi nhận nhiệm vụ xuất sư ")
	elseif (HaveMagic(54) >= 0) then		-- 做完了40级任务,漫天花雨
		nt_setTask(2,50*256)
		Talk(1,"","Ta đã chỉnh lý lại trạng thái nhiệm vụ của ngươi. Ngươi đã hoàn thành nhiệm vụ cấp 40.")
	elseif (HaveMagic(50) >= 0) then		-- 做完了30级任务,追心箭
		nt_setTask(2,40*256)
		Talk(1,"","Ta đã chỉnh lý lại trạng thái nhiệm vụ của ngươi. Ngươi đã hoàn thành nhiệm vụ cấp 30.")
	elseif (HaveMagic(47) >= 0) then		-- 做完了20级任务,夺魂镖
		nt_setTask(2,30*256)
		Talk(1,"","Ta đã chỉnh lý lại trạng thái nhiệm vụ của ngươi. Ngươi đã hoàn thành nhiệm vụ cấp 20.")
	elseif (HaveMagic(43) >= 0) then		-- 做完了10级任务,唐门暗器
		nt_setTask(2,20*256)
		Talk(1,"","Ta đã chỉnh lý lại trạng thái nhiệm vụ của ngươi. Ngươi đã hoàn thành nhiệm vụ cấp 10.")
	else
		nt_setTask(2,10*256)
		Talk(1,"","Ta đã chỉnh lý lại trạng thái nhiệm vụ của ngươi. Ngươi đã có thể nhận nhiệm vụ cấp 10.")
	end
end;

function tm_check_no()
	Say("Môn chủ phái ngươi đến đây làm gì??",2,"Xin đưa tại hạ về Tổng đàn!/return_yes","Ta phải đi làm việc khác đây/return_no")
end

function Uworld1000_jiaoyutangmen()
	nt_setTask(1000,260)
	Msg2Player("Đệ tử tiếp dẫn Đường Môn bảo bạn đã là đệ tử của môn phái, có thể trực tiếp đi gặp Long Ngũ nói chuyện.")
end

function no()
end;
